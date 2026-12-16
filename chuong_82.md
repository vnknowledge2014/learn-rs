# Chương 82: Phân tích kỹ thuật bằng Rust — Nến, Chỉ báo & Bẫy nhìn trộm tương lai (Technical Analysis — OpenAlgo I)

## Giới thiệu & Mục tiêu học tập

> ⚠️ **Đây là tài liệu kỹ thuật phần mềm, không phải lời khuyên đầu tư.** Mọi chuỗi nến và kết quả thí nghiệm trong chương đều được sinh từ bộ tạo số giả ngẫu nhiên tất định với hạt giống cố định. Mục tiêu duy nhất của chương là rèn luyện tư duy thiết kế API chống lỗi, biểu diễn số học chính xác và chứng minh bất biến nhân quả bằng kiểm thử tự động trong Rust 2024.

Ba chương từ Chương 82 đến [Chương 84](./chuong_84.md) chuyển thể toàn bộ phần lập trình được của giáo trình **OpenAlgo** sang **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài). Kho giáo trình gốc của OpenAlgo gồm hàng trăm bài học viết bằng Python xoay quanh chỉ báo kỹ thuật, định giá quyền chọn và chênh lệch giá thống kê; trong đó, nhóm kiến thức cốt lõi nhất không nằm ở cú pháp thư viện có sẵn mà ở khả năng **tự cài đặt, tự chứng minh và tự kiểm chứng** từng công thức từ con số không. Chương 82 mở đầu chuỗi ba chương này với toàn bộ nền tảng **Phân tích kỹ thuật (*Technical Analysis*)**: dữ liệu nến OHLCV, nhận diện mẫu hình nến, bộ chỉ báo động lượng/xu hướng/biến động (SMA, EMA, WMA, RSI, MACD, Dải Bollinger, ATR) và định cỡ vị thế theo rủi ro.

Nếu chỉ xem phân tích kỹ thuật là tập hợp công thức cộng trừ nhân chia, người lập trình có thể viết xong trong một buổi chiều rồi vướng ngay vào ba thảm họa sản xuất lặp đi lặp lại trong ngành giao dịch định lượng:

1. **Ảo ảnh kiểm định từ bẫy nhìn trộm tương lai (*Look-Ahead Bias* / *Repainting*)**: Trong phần mềm Python dùng `pandas`, chỉ một tham số tưởng chừng vô hại như `rolling(20, center=True)`, chuẩn hóa toàn chuỗi bằng `price / price.max()`, lấp giá trị khuyết hai chiều bằng `bfill()`, hoặc phát tín hiệu tại `close[t]` rồi giả định khớp lệnh ở chính `close[t]` đã lén đưa thông tin từ `t + 1` trở đi ngược về thời điểm `t`. Hệ quả kinh điển là hàng loạt chiến lược đạt đường vốn tăng `300%/năm` trong mô phỏng quá khứ nhưng lập tức thua lỗ ngay ngày đầu triển khai thật vì ngoài đời thực không ai biết giá đỉnh toàn cục hay giá đóng cửa tương lai trước khi phiên khép lại.
2. **Lệch kết quả giữa các nền tảng (*Seeding & Convention Drift*)**: Rất nhiều nhóm kỹ sư mất hàng tuần truy tìm một "lỗi không tồn tại" khi đối chiếu giá trị EMA, RSI hay Bollinger giữa TradingView, TA-Lib và mã Python tự viết. Lý do không nằm ở sai số ngẫu nhiên mà ở các quy ước khởi tạo và định nghĩa khác nhau: EMA mồi bằng `price[0]` cho kết quả khác hẳn EMA mồi bằng `SMA(period)` trong suốt vài chục phiên đầu; RSI làm mượt kiểu Wilder ($\alpha = 1/n$) chạy chậm hơn hẳn RSI chuẩn Cutler dùng SMA; còn dải Bollinger dùng độ lệch chuẩn tổng thể chia cho $n$ thay vì độ lệch chuẩn mẫu chia cho $n - 1$. Nếu không khóa rõ quy ước bằng mã nguồn tường minh và bài test đối chiếu, tín hiệu sản xuất và tín hiệu nghiên cứu sẽ lệch pha liên tục.
3. **Sụp đổ im lặng vì dữ liệu bẩn, `NaN` và giả định phân phối chuẩn `2σ`**: Dữ liệu thị trường thực tế luôn có lỗi (nến thiếu thanh khoản `range == 0`, giá `low <= 0`, hoặc `high < low` do lỗi ghép gói tin), phép chia `0.0 / 0.0` khi không có phiên giảm nào biến toàn bộ chuỗi RSI phía sau thành `NaN`, và phép tính phương sai bằng dấu phẩy động đôi khi cho `-1e-16` làm `sqrt()` trả ra `NaN`. Nguy hiểm hơn, thói quen tin rằng "95% giá nằm trong dải Bollinger $2\sigma$" dựa trên hai giả định sai lầm về tính độc lập và phân phối chuẩn — trong thực nghiệm tất định của chính chương này, ngay cả bước ngẫu nhiên phân phối đều không hề có đuôi béo cũng ghi nhận **`13,5%`** số nến vượt ra ngoài dải (`65 / 480` phiên), cao gần gấp ba lần con số `5%` trong sách giáo khoa.

Kế thừa biểu diễn tiền tệ bằng số nguyên tick và xử lý tràn số từ [Chương 03](./chuong_03.md), bố cục bộ nhớ Stack và lát cắt bất biến `&[T]` từ [Chương 09](./chuong_09.md), xử lý giá trị khuyết tường minh bằng `Option` từ [Chương 11](./chuong_11.md), nguyên tắc hàm thuần túy không tác dụng phụ từ [Chương 13](./chuong_13.md), kỷ luật kiểm thử bất biến tại [Chương 55](./chuong_55.md) và bài học về chi phí ma sát lẫn chống nhìn trộm tương lai của động cơ khớp lệnh ở [Chương 69](./chuong_69.md), toàn bộ crate [code/ch82/src/main.rs](./code/ch82/src/main.rs) biến **tính nhân quả** thành ràng buộc trực tiếp trong chữ ký hàm Rust. Từ nền tảng chỉ báo và định cỡ ATR ở đây, bạn sẽ bước tiếp sang định giá quyền chọn Black-Scholes ở [Chương 83](./chuong_83.md) và giao dịch cặp đồng liên kết với bộ lọc Kalman ở [Chương 84](./chuong_84.md) (mọi thuật ngữ chuẩn hóa Việt–Anh có thể tra cứu tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập:
- Thiết kế cấu trúc nến OHLCV bằng số nguyên tick và kiểm tra tính hợp lệ dữ liệu.
- Cài đặt bộ nhận diện mẫu hình nến thuần túy bằng phép nhân chéo tránh chia cho không.
- Chứng minh bất biến chống nhìn trộm tương lai qua lát cắt tiền tố và kiểm thử cắt ngắn.
- Phân biệt ba cách khởi tạo EMA, làm mượt Wilder cho RSI và độ trễ kép của MACD.
- Giải thích vì sao giá bước ngẫu nhiên vi phạm ngưỡng chuẩn hai độ lệch chuẩn của dải Bollinger.
- Tính biên độ thật có khoảng nhảy qua đêm và định cỡ vị thế nghịch biến theo biến động ATR.

---

## Hình tượng hóa đời sống

Để nắm vững bản chất của toàn bộ bộ chỉ báo trước khi bước vào từng dòng mã nguồn và đẳng thức toán học, hãy hình dung bảng phân tích kỹ thuật giống như **bảng đồng hồ trên buồng lái một chiếc tàu thủy đi qua vùng biển động**. Không một chiếc đồng hồ nào nhìn thấy được con sóng sắp tới phía trước đường chân trời; chúng chỉ đo gia tốc, hướng gió, độ rung thân tàu và mực nước **tính đến đúng giây hiện tại**, để thuyền trưởng quyết định nên giữ nguyên buồm hay hạ bớt tải trọng:

```text
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG BUỒNG LÁI TÀU THỦY: NẾN, BỘ LỌC TRÍ NHỚ, ĐỒNG HỒ ĐỘNG LƯỢNG & CỔNG THỜI GIAN │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                │
│  [1] MỘT CÂY NẾN OHLCV = BIÊN BẢN ĐO SÓNG TRONG MỘT CA TRỰC                                    │
│          ╷ high (đỉnh sóng)         • Thân  = |close − open|     (thắng thế ròng của ca)       │
│          │                          • Bóng trên = high − max(O,C) (phe bán đạp xuống từ đỉnh)  │
│       ┌──┴──┐ close                 • Bóng dưới = min(O,C) − low  (phe mua kéo lên từ đáy)     │
│       │█████│                       • Bóng dưới dài + thân nhỏ ở đỉnh = Búa (Hammer):          │
│       │█████│                         sóng đánh tụt sâu nhưng tàu vẫn trồi lên được!           │
│       └──┬──┘ open                                                                             │
│          │                                                                                     │
│          ╵ low (đáy sóng)                                                                      │
│                                                                                                │
│  [2] SMA VS EMA = SỔ CHẤM CÔNG PHẲNG VS TRÍ NHỚ MỜ DẦN THEO HÀM MŨ                             │
│      • SMA(5):  [20% | 20% | 20% | 20% | 20%]  (giá cũ thứ 6 rơi khỏi cửa sổ → NHẢY ĐỘT NGỘT)  │
│      • EMA(5):  α = 2/(5+1) = 0,333            (33% mới nhất, 22%, 15%, 10%, 7%... mờ dần)     │
│      • WMA(5):  [1/15 | 2/15 | 3/15 | 4/15 | 5/15] (dốc tuyến tính, nặng dần về hiện tại)      │
│                                                                                                │
│  [3] CỔNG THỜI GIAN CHỐNG NHÌN TRỘM = CHE KÍN NHẬT KÝ NGÀY MAI                                 │
│      ✗ SAI:  tính `norm = price[t] / max(price[0..N])`  → biết trước đỉnh cao nhất tương lai!  │
│      ✗ SAI:  tính `signal[t]` từ `close[t]` rồi giả định khớp tại chính `close[t]`!            │
│      ✓ ĐÚNG: CẮT ĐỨT MẢNG TẠI `t`: `ind(&price[..=t])[t] == ind(&price)[t]`                    │
│              Nếu cắt bỏ tương lai mà giá trị tại `t` đổi dù chỉ `1e-12` → BẪY NHÌN TRỘM!       │
│                                                                                                │
│  [4] RSI & ATR = CÂN KÉO CO ĐỘNG LƯỢNG & THƯỚC ĐO KHOẢNG NHẢY THỦY TRIỀU                       │
│      • RSI = 100 − 100/(1 + tăng_TB / giảm_TB)                                                 │
│        [!] Tàu đang xuôi dòng thác xiết: RSI dính trên 70 (thậm chí gần 100) suốt nhiều tuần!  │
│      • True Range = max(high − low, |high − prev_close|, |low − prev_close|)                   │
│        Đêm qua tàu trôi 25 hải lý ngoài giờ trực (`gap`) → hai vế sau bắt trọn khoảng nhảy!    │
│        Sóng cao gấp 10 lần → tự động giảm tải hàng xuống 1/10 để tiền rủi ro không đổi!        │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn hình ảnh ẩn dụ trên tóm gọn lý do vì sao câu cửa miệng của mọi kỹ sư định lượng giàu kinh nghiệm lại là: **chỉ báo không dự báo tương lai — chúng chỉ nén quá khứ thành những đại lượng dễ quan sát hơn**. Khi dùng SMA, bạn chấp nhận hiệu ứng "vách đá rơi" mỗi khi một phiên biến động mạnh rời khỏi cửa sổ $N$ phiên. Khi chuyển sang EMA hay làm mượt Wilder của RSI, bạn đánh đổi sự mượt mà lấy một cái đuôi trí nhớ vô hạn phụ thuộc vào điểm mồi ban đầu. Và quan trọng nhất, dù dùng chỉ báo nào, phép kiểm tra tối thượng luôn là nhát kéo cắt đôi trục thời gian tại chỉ số $t$: toàn bộ thông tin nằm bên phải đường cắt không được phép chạm tới bất kỳ byte bộ nhớ nào trong quá trình tính toán giá trị tại $t$.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Mô hình Nến OHLCV Số nguyên (`Price = i64`), Xác thực & Nhận diện Mẫu hình Nhân chéo

Một cây nến tài chính tiêu chuẩn nén toàn bộ diễn biến khớp lệnh của một khung thời gian (phút, giờ, ngày) vào sáu trường dữ liệu gọi là **OHLCV** (*Open, High, Low, Close, Volume*). Trong `code/ch82/src/main.rs`, tương tự quy ước tiền tệ nguyên tử ở [Chương 69](./chuong_69.md), giá không bao giờ lưu bằng `f64` mà dùng bí danh **`pub type Price = i64;`** (đại diện cho số *tick*, với `1 tick = 0,01` đơn vị tiền tệ). Toàn bộ cấu trúc `Candle` triển khai `#[derive(Debug, Clone, Copy, PartialEq, Eq)]`, nằm gọn trên **Stack** với kích thước cố định **`48` byte** (`6` trường $\times$ `8` byte, không có trường đệm dư thừa và `0` cấp phát Heap):

```text
BỐ CỤC BỘ NHỚ STACK CỦA `Candle` (48 BYTE) & CỬA SỔ ĐỌC `&history[..=i]` (`ch82`)
───────────────────────────────────────────────────────────────────────────────────────────────

  A. `Candle` (48 byte liên tiếp trên Stack — `Copy`, 0 Heap):
     ┌──────────────┬──────────────┬──────────────┬──────────────┬──────────────┬──────────────┐
     │ timestamp    │ open         │ high         │ low          │ close        │ volume       │
     │ (u64, 8B)    │ (i64, 8B)    │ (i64, 8B)    │ (i64, 8B)    │ (i64, 8B)    │ (u64, 8B)    │
     └──────────────┴──────────────┴──────────────┴──────────────┴──────────────┴──────────────┘

  B. Khoảng cách hình học rút ra từ 4 mức giá (toàn bộ là số nguyên `Price` chính xác tuyệt đối):
     • `body()`       = (close - open).abs()
     • `range()`      = high - low
     • `upper_wick()` = high - open.max(close)
     • `lower_wick()` = open.min(close) - low

  C. Ranh giới mượn lát cắt nhân quả `detect_pattern(&candle[..=i])` tại nến i = 100:
     candle: [ #0 | #1 | ... | #99 | #100 || #101 | #102 | ... | #499 ]
             ◄────── &candle[..=100] ─────►  ▲ TƯỜNG CÁCH LY KIỂU LÁT CẮT
                        [R - -]                (Mọi phần tử ≥ 101 hoàn toàn VÔ HÌNH
             • last()  -> Some(&candle[100])    trong không gian địa chỉ của lát cắt!)
             • len().checked_sub(2) -> Some(98)? Không! `len = 101`, `101 - 2 = 99` -> `&candle[99]`
```

Ba chi tiết thiết kế trong tầng nến và mẫu hình của `code/ch82/src/main.rs` bảo vệ hệ thống khỏi những lỗi âm thầm nguy hiểm nhất:

1. **Cổng kiểm tra tính toàn vẹn dữ liệu (`Candle::is_valid`)**: Dữ liệu thị trường thực tế thu từ các nhà cung cấp hay gói tin mạng rất hay xuất hiện bản ghi hỏng: giá trị `0` khi cổ phiếu chưa giao dịch, đỉnh `high < low` do lỗi ghép cột, hoặc `close > high` do trễ cập nhật tick cuối phiên. Chỉ một cây nến sai lọt vào chuỗi dữ liệu sẽ làm hỏng âm thầm `true_range` (ra số âm!), kéo lệch ATR và bẻ cong mọi đường trung bình phía sau mà không phát ra ngoại lệ nào. Hàm `is_valid()` khóa cứng sáu bất đẳng thức vật lý của một cây nến hợp lệ: `high >= low`, `high >= open`, `high >= close`, `low <= open`, `low <= close`, và `low > 0`.
2. **Phép nhân chéo số nguyên trong `is_doji` (tránh `f64` và chia cho `0`)**: Một cây nến *Doji* biểu thị sự giằng co cân bằng khi thân nến chỉ chiếm tỷ lệ rất nhỏ so với biên độ toàn phiên — ví dụ ngưỡng `threshold_bps = 500` phần vạn (`5%`). Nếu lập trình viên viết ngây thơ bằng số thực `(n.body() as f64 / n.range() as f64) * 10_000.0 <= threshold_bps as f64`, nến đứng yên hoàn toàn (`high == low`, `range() == 0`) sẽ gây phép chia `0.0 / 0.0` ra `NaN` và trả về `false` sai lệch hoàn toàn! Trong `ch82`, `is_doji` xử lý riêng `if n.range() == 0 { return true; }`, rồi biến phép chia thành **phép nhân chéo trên `i64`**:
   $$n.\text{body}() \times 10\,000 \le n.\text{range}() \times \text{threshold\_bps}$$
   Cách viết này vừa triệt tiêu hoàn toàn sai số làm tròn dấu phẩy động, vừa chạy bằng một lệnh nhân nguyên duy nhất trên CPU. (Lưu ý biên tràn số: với `Price` cỡ hàng tỷ tick, ta có thể nâng lên `i128` hoặc `checked_mul` tương tự [Chương 69](./chuong_69.md).)
3. **Thứ tự ưu tiên mẫu hình và an toàn chỉ số với `checked_sub(2)`**: Hàm `detect_pattern(history: &[Candle])` nhận một lát cắt lịch sử và chỉ nhìn tối đa hai nến cuối cùng: `history.last()` (nến hiện tại $n$) và `history.len().checked_sub(2)` (nến liền trước $q$). Dùng `checked_sub(2)` thay cho phép trừ thô `history.len() - 2` giúp tránh lỗi **tràn dưới `usize` (*underflow panic*)** khi lát cắt chỉ có `0` hoặc `1` phần tử ở đầu chuỗi. Đồng thời, thứ tự kiểm tra đặt cặp hai nến (`BullishEngulfing`, `BearishEngulfing`) **trước** các mẫu đơn nến (`Doji`, `Hammer`, `ShootingStar`), tránh việc một nến nhấn chìm có bóng dưới dài vô tình bị phân loại nhầm thành `Hammer`. Về mặt ứng dụng định lượng, cần nhấn mạnh: mẫu hình nến đơn lẻ không phải tín hiệu dự báo tự thân; giá trị của chúng nằm ở việc **xác nhận bối cảnh** khi xuất hiện tại vùng quá bán/hỗ trợ do các chỉ báo khác dựng ra.

---

### 2. Bất biến Chống Nhìn Trộm Tương Lai (*Look-Ahead Causality*), Độ dài Chuỗi & Độ phức tạp

Mọi chỉ báo kỹ thuật hợp lệ đều phải thỏa mãn **tiên đề nhân quả thời gian rời rạc**: với mọi chuỗi đầu vào $P = [p_0, p_1, \dots, p_{N-1}]$ và tại mọi thời điểm $t \in [0, N)$, giá trị chỉ báo $I_t$ chỉ được phép phụ thuộc vào tiền tố $P_{0..=t}$:

$$I(P)[t] \equiv I(P[0..=t])[t] \qquad \forall\, t \in \{0, 1, \dots, N-1\}$$

Trong Rust, cách tốt nhất để khiến vi phạm tiên đề này **khó xảy ra một cách tự nhiên** là thiết kế kiến trúc ở tầng chữ ký hàm và kiểu trả về dựa trên ba nguyên tắc sau:

1. **Cách ly không gian bộ nhớ bằng lát cắt tiền tố `&slice[..=i]`**: Khi gọi một hàm chỉ báo đơn điểm như `sma(&price[..=i], period)`, `bollinger(&price[..=i], period, 2.0)` hay `detect_pattern(&candle[..=i])`, bộ mượn của Rust chỉ trao cho hàm một con trỏ béo `(ptr, len = i + 1)` trên bộ nhớ chỉ đọc. Mọi phần tử từ `i + 1` trở đi nằm hoàn toàn **ngoài biên độ dài `len`** của lát cắt; hàm được gọi thậm chí không có cách nào chạm tới dữ liệu tương lai nếu không vi phạm giới hạn mảng (mà `rustc` lập tức chặn bằng kiểm tra biên lúc chạy).
2. **Luôn trả `Vec<Option<T>>` có cùng độ dài với đầu vào (`out.len() == input.len()`)**: Một lỗi thiết kế kinh điển ở các thư viện tự chế là trả về một mảng ngắn hơn đầu vào dài $N - (\text{period} - 1)$ sau khi cắt bỏ giai đoạn làm ấm (*warmup*). Chỉ cần người dùng quên cộng bù độ lệch `period - 1`, tín hiệu tại chỉ số `k` của chỉ báo bị áp vào cây nến `k` thay vì `k + period - 1` — thực chất là **dịch ngược toàn bộ đường chỉ báo về quá khứ**, tạo ra một dạng nhìn trộm tương lai cực kỳ khó phát hiện! Trả `Vec<Option<T>>` cùng độ dài, điền `None` cho mọi vị trí chưa đủ dữ liệu, ép chặt phần tử `out[i]` luôn thẳng hàng $1\text{-}1$ với `candle[i]`. Hệ thống kiểu `Option<T>` của Rust cũng buộc người gọi phải xử lý tường minh trạng thái chưa đủ dữ liệu bằng mẫu `match`, `?`, `.unwrap()` hoặc `.flatten()`, chấm dứt thói quen điền số `0.0` giả vào đầu chuỗi gây nhiễu lệnh.
3. **Đánh đổi giữa `O(N · P)` an toàn và `O(N)` cửa sổ trượt trong `sma_series`**: Quan sát kỹ cài đặt `sma_series` trong `code/ch82/src/main.rs`:
   `(0..price.len()).map(|i| sma(&price[..=i], period)).collect()`
   Độ phức tạp của cách viết này là $O(N \cdot P)$ thay vì $O(N)$ của thuật toán tổng cộng dồn cửa sổ trượt (`running_sum += price[i] - price[i - period]`). Tại sao trong tầng nghiên cứu và chuẩn đối chiếu ta ưu tiên gọi `sma(&price[..=i], period)`? Ngoài việc chứng minh trực quan tính nhân quả bằng lát cắt `&price[..=i]`, tổng cộng dồn trên `f64` sau hàng triệu bước cộng-trừ có thể tích tụ **sai số triệt tiêu (*catastrophic cancellation*)** khiến giá trị trôi khỏi trung bình thật của $P$ phần tử cuối, đặc biệt nếu xuất hiện một phiên giá nhảy vọt rồi rút xuống. Khi nâng cấp lên đường ống tần suất cao với $P$ lớn (`P = 200` hay `500`), bạn có thể chuyển sang bộ cộng dồn cửa sổ trượt hoặc định kỳ tính lại tổng sau mỗi `K` bước để vừa đạt $O(N)$ vừa giữ sai số $f64$ dưới ngưỡng kiểm tra bất biến cắt ngắn.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy của bạn về biểu diễn nến OHLCV, mẫu hình và thiết kế API chống nhìn trộm tương lai qua ba câu hỏi sau:

1. Trong `is_doji(n, threshold_bps)`, điều gì xảy ra nếu ta bỏ dòng `if n.range() == 0 { return true; }` vì nghĩ phép nhân chéo `n.body() * 10_000 <= n.range() * threshold_bps` không có phép chia nên đã an toàn? Còn trường hợp `threshold_bps < 0` hoặc `n` là nến lỗi `high < low` thì sao?
2. Trong `detect_pattern(history: &[Candle])`, nếu lập trình viên viết `if history.len() >= 2 { let q = &history[history.len() - 2]; ... }` thay cho `checked_sub(2)`, cả hai có tương đương không, và vì sao dùng `checked_sub(2)` vẫn được ưa chuộng hơn?
3. Giả sử một lập trình viên gọi `let clean: Vec<f64> = sma_series(&price, 20).into_iter().flatten().collect();` rồi chạy vòng lặp `for (i, s) in clean.iter().enumerate() { if price[i] > *s { buy(i); } }`. Lỗi nghiêm trọng gì vừa xảy ra?

- **Phân tích**:
  1. Nếu `n` là một cây nến hợp lệ có `range() == 0` (`high == low`), ta bắt buộc có `open == close == high == low`, nên `body() == 0`. Khi đó phép nhân chéo cho `0 <= 0`, vẫn trả `true`! Nhưng nếu `n` chưa qua cổng `is_valid()` mà có lỗi `high < low`, thì `range()` âm khiến vế phải âm và trả `false` bất thường, hoặc với `threshold_bps` lớn kết hợp giá trị tick cực lớn có thể tràn `i64`. Giữ chốt `if n.range() == 0 { return true; }` giúp ý định nghiệp vụ ("phiên không biến động giá là Doji cực đoan") rõ ràng tuyệt đối ngay ở dòng đầu hàm.
  2. Về mặt hành vi lúc chạy cho kiểu `usize`, `if history.len() >= 2` cũng bảo vệ được phép trừ `history.len() - 2`. Tuy nhiên, `history.len().checked_sub(2).map(|i| &history[i])` gắn trực tiếp điều kiện kiểm tra vào chính phép tính chỉ số thay vì tách rời thành một khối `if` dễ bị vô tình sửa điều kiện sau này, đồng thời trả về `Option<&Candle>` hòa nhập mượt mà vào luồng `if let Some(q)` chuẩn mực của Rust.
  3. Lời gọi `.flatten()` đã **xóa sạch `19` phần tử `None` đầu tiên** của chuỗi `sma_series(&price, 20)`! Kết quả là `clean[0]` thực chất chứa `SMA(20)` của nến thứ `19` (`price[0..=19]`), nhưng vòng lặp lại đem `clean[0]` so sánh với `price[0]`! Toàn bộ tín hiệu giao dịch bị **dịch sớm sang trái `19` phiên** — nhìn trộm thẳng vào tương lai `19` cây nến! Đây chính là lý do sống còn khiến `sma_series` phải giữ nguyên độ dài với `Option::None` ở đầu và không bao giờ khuyến khích `.flatten()` trước khi ghép chỉ số thời gian.
</details>

---

### 3. Trung bình động (`SMA`, `EMA`, `WMA`) & Bài toán Khởi tạo EMA

Ba đường trung bình động trong `code/ch82/src/main.rs` đại diện cho ba cách phân phối trọng số quá khứ khác nhau trên cùng một cửa sổ giá đóng cửa $p_t$:

1. **Trung bình động đơn giản (`sma`, `sma_series`)**: Phân phối trọng số phẳng $\frac{1}{n}$ cho đúng $n$ phiên gần nhất:
   $$\text{SMA}_n(t) = \frac{1}{n} \sum_{k=0}^{n-1} p_{t-k}$$
   Hạn chế kinh điển của SMA là hiệu ứng "hai cú nhảy": một phiên tăng đột biến làm SMA nhảy lên lúc bước vào cửa sổ ở $t$, và khiến SMA giật tụt xuống đúng $n$ phiên sau đó khi rơi ra khỏi cửa sổ, dù giá hiện tại không hề nhúc nhích.
2. **Trung bình động có trọng số tuyến tính (`wma`)**: Gán trọng số tăng tuyến tính từ $1$ cho phiên cũ nhất đến $n$ cho phiên mới nhất, chia cho tổng cấp số cộng $\frac{n(n+1)}{2}$:
   $$\text{WMA}_n(t) = \frac{\sum_{k=1}^{n} k \cdot p_{t - n + k}}{\frac{n(n+1)}{2}}$$
   Nhờ đặt trọng số lớn gấp $n$ lần vào giá mới nhất so với giá cũ nhất ở mép cửa sổ, trên một chuỗi giá tăng dần, `wma` luôn bám sát giá hơn `sma` (như kiểm chứng trong bài test `wma_weights_recent_prices_more`).
3. **Trung bình động lũy thừa (`ema_series`)**: Thay vì cắt cụt trí nhớ tại cửa sổ $n$, EMA sử dụng hệ số làm mượt $\alpha = \frac{2}{n + 1}$ theo công thức đệ quy bậc nhất:
   $$\text{EMA}_n(t) = \alpha \cdot p_t + (1 - \alpha) \cdot \text{EMA}_n(t - 1)$$
   Khai triển đệ quy này cho thấy trọng số của giá ở $k$ phiên trước giảm theo cấp số nhân $\alpha (1 - \alpha)^k$ — mọi mức giá trong quá khứ đều giảm dần mãi mãi chứ không bao giờ biến mất đột ngột. Trên dữ liệu thực nghiệm `gen_candle(500, 2024)` trong `code/ch82/src/main.rs`, khi giá tại nến `499` đứng ở `9589`, `EMA(20)` đạt **`9637,7`** bám sát giá hơn hẳn so với `SMA(20)` ở mức **`9654,5`**.

Điểm kỹ thuật mà hầu hết tài liệu nhập môn bỏ qua nằm ở **chi tiết khởi tạo hạt giống `ema[period - 1]`**: công thức đệ quy cần giá trị trước đó, vậy phần tử đầu tiên lấy từ đâu? Có ba quy ước tồn tại song song trong ngành, dẫn tới sai số khởi đầu suy giảm theo hàm mũ $(1 - \alpha)^{t - n + 1}$:

| Quy ước khởi tạo EMA | Cách cài đặt | Giá trị mồi (`n = 20`, $\alpha \approx 0{,}0952$) | Hệ quả thực tế khi đối chiếu đa nền tảng |
|---|---|---|---|
| **Mồi bằng `SMA(n)`** (*chuẩn ngành, dùng trong `ch82`*) | Trả `None` cho `0..n-1`; đặt `out[n-1] = Some(SMA(price[..n]))` rồi đệ quy từ `n`. | Bằng đúng trung bình `n` phiên đầu tại `n - 1`. | Khớp chuẩn TA-Lib, TradingView Pine Script `ta.ema`; cần tối thiểu `n` phiên làm ấm. |
| **Mồi bằng `price[0]`** (`pandas ewm(adjust=False)`) | Đặt `out[0] = Some(price[0])` ngay tại chỉ số `0` rồi lặp tiếp. | Bị neo chặt vào một điểm đơn lẻ `price[0]` có thể nhiễu nặng. | Có giá trị ngay từ phiên `0`, nhưng lệch rõ rệt so với chuẩn SMA trong `2n–3n` phiên đầu. |
| **Mồi bằng `0.0`** | Đặt `e = 0.0` trước vòng lặp `0..N`. | Kéo đường EMA cắm xuống gần `0` ở đầu chuỗi. | Sai lệch nghiêm trọng đầu chuỗi; tuyệt đối không được dùng trong giao dịch trực tiếp. |

Với $\alpha = \frac{2}{21} \approx 0{,}0952$, sai số khác biệt giữa hai điểm mồi ban đầu giảm xuống dưới `1%` giá trị ban đầu sau khoảng $\frac{\ln(0{,}01)}{\ln(1 - 0{,}0952)} \approx 46$ phiên — tức hơn hai tháng giao dịch theo nến ngày! Đó là lý do mọi kiểm định nghiêm túc đều phải **loại bỏ giai đoạn đốt nóng (*burn-in*)** ít nhất $2n$ đến $3n$ phiên trước khi tính hiệu suất hay so sánh hai hệ thống.

---

### 4. RSI (*Wilder Smoothing*) & Dấu vết Căn chỉnh Chỉ số trong MACD

**Chỉ số sức mạnh tương đối (*RSI — Relative Strength Index*)** do J. Welles Wilder đề xuất quy đổi tương quan giữa lực tăng trung bình và lực giảm trung bình về thang đo giới hạn $[0, 100]$:

$$\text{RS}_t = \frac{\text{up\_avg}_t}{\text{down\_avg}_t}, \qquad \text{RSI}_t = 100 - \frac{100}{1 + \text{RS}_t}$$

Ba chi tiết triển khai trong `rsi_series` và `from_up_down` của `code/ch82/src/main.rs` quyết định hoàn toàn tính đúng đắn số học của chỉ báo này:

1. **Độ trễ khởi động `period + 1` giá (khác với `SMA` và `EMA`)**: Trong khi `sma_series` và `ema_series` dùng trực tiếp $n$ mức giá nên có giá trị đầu tiên tại chỉ số **`period - 1`**, `rsi_series` tính toán trên **hiệu số giữa hai phiên liên tiếp** $d_i = p_i - p_{i-1}$. Để có đủ `period` hiệu số đầu tiên ($i = 1 \dots \text{period}$), chuỗi đầu vào bắt buộc phải có ít nhất **`period + 1`** phần tử! Do đó, hàm kiểm tra `if period == 0 || price.len() <= period { return out; }` và đặt giá trị hợp lệ đầu tiên tại chỉ số **`period`** (với `RSI(14)`, các chỉ số `0..=13` đều là `None`, chỉ số `14` là điểm `Some` đầu tiên).
2. **Làm mượt kiểu Wilder ($\alpha = 1/n$) vs EMA chuẩn ($\alpha = 2/(n+1)$)**: Sau mức trung bình đơn giản đầu tiên trên `1..=period`, hàm cập nhật:
   $$\text{up\_avg}_t = \frac{\text{up\_avg}_{t-1} \cdot (n - 1) + \text{gain}_t}{n}$$
   Phép cập nhật này tương đương chính xác với một đường EMA có hệ số làm mượt $\alpha = \frac{1}{n}$ — tức tương ứng với chu kỳ EMA chuẩn là $N_{\text{ema}} = 2n - 1$ (như vậy `RSI(14)` có trí nhớ làm mượt dài tương đương `EMA(27)`!).
3. **Rào chắn chia cho không trong `from_up_down`**: Khi thị trường tăng liên tục không có một phiên giảm nào (`down < 1e-12`), tỉ lệ `up / down` tiến ra vô cực — nếu chia thẳng, Rust trả `f64::INFINITY` hoặc `NaN` (khi cả `up` và `down` đều bằng `0` trên chuỗi giá phẳng). Hàm `from_up_down` chặn hai trường hợp biên này trước khi chia: trả **`50.0`** (trung tính tuyệt đối) khi cả `up < 1e-12` và `down < 1e-12`, và trả **`100.0`** khi `down < 1e-12` mà `up > 0`. Điều này bảo đảm bất biến $0 \le \text{RSI} \le 100$ luôn đứng vững trong mọi trường hợp cực đoan (`rsi_always_stays_within_0_and_100`).

Tiếp nối RSI, **MACD (*Moving Average Convergence Divergence*)** trong `code/ch82/src/main.rs` là ví dụ kinh điển cho khái niệm **"chỉ báo của chỉ báo"**: lấy hiệu của hai EMA (`fast = 12`, `slow = 26`), rồi chạy tiếp một EMA thứ ba (`signal = 9`) trên chính hiệu số đó. Thách thức cài đặt tinh tế nhất trong `macd_series` là **giữ thẳng hàng chỉ số thời gian** giữa hai chuỗi có độ dài khả dụng khác nhau: `ema_fast` bắt đầu có giá trị ở chỉ số `11`, `ema_slow` ở chỉ số `25`, và `signal_ema` lại cần thêm `9` điểm liên tiếp của `macd_line`!

```text
VẾT THỰC THI & CĂN CHỈ SỐ `macd_series(price, fast=12, slow=26, signal=9)` (`ch82`)
───────────────────────────────────────────────────────────────────────────────────────────────

  Chỉ số nến `i`:  0 ... 10 | 11 ... 24 | 25   26   27 ... 32 | 33   34 ... 499
  ─────────────────────────────────────────────────────────────────────────────────────────────
  ema_fast (12):   [ None ] | [ Some  ] | [ Some ...          | Some ...      ]  (ấm tại i=11)
  ema_slow (26):   [ None ...         ] | [ Some ...          | Some ...      ]  (ấm tại i=25)
                                            │    │    │    │    │
                                            ▼    ▼    ▼    ▼    ▼
  macd_line[k]:     (chỉ đẩy k = 0 từ i=25) k=0  k=1  k=2  k=7  k=8 ... k=474    (len = 475)
  source_indices[k]:                        i=25 i=26 i=27 i=32 i=33 ... i=499    (lưu vết gốc!)
                                            │                   │
                                            ▼                   ▼
  signal_ema(9):                           [ None (k=0..7) ]   [ Some(s) từ k=8 ]
                                                                │
                                            ┌───────────────────┘ (ghi ngược vào `out[source_indices[k]]`)
                                            ▼
  out[i] (len=500): [ None (i = 0 ..= 32)                     | Some(MacdValue) từ i = 33! ]
                                                                (33 = (26 - 1) + (9 - 1) = slow + signal - 2)
```

Nhìn vào vết căn chỉnh trên, hai hệ quả kiến trúc lập tức lộ diện:
- **Không gian đệm trung gian giữ nguyên tính nhân quả**: Dù `macd_line` nén các phần tử hợp lệ lại bắt đầu từ `k = 0`, mảng song song `source_indices` lưu ánh xạ $k \mapsto i$ bảo đảm kết quả tại `k = 8` được đặt vào chính xác `out[33]` (tức cây nến thứ `34`, khi tổng độ trễ làm ấm đạt `slow + signal - 2 = 33` phiên, còn độ trễ ổn định hoàn toàn khoảng `26 + 9 = 35` phiên).
- **Đánh đổi giữa độ trễ và nhiễu giao cắt**: Trên `500` cây nến ngẫu nhiên `gen_candle(500, 2024)`, biểu đồ `histogram = macd - signal` đổi dấu tới **`42` lần** (trung bình gần `1` tín hiệu mỗi `11` phiên!). Phần lớn các lần cắt qua `0` đó là nhiễu thuần túy; nếu biến thành lệnh mua bán thật, mức phí sàn và trượt giá như đã mô phỏng ở [Chương 69](./chuong_69.md) sẽ nhanh chóng bào mòn toàn bộ vốn gốc.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm tra mức độ thông hiểu của bạn về quy ước khởi tạo EMA, làm mượt Wilder cho RSI và kiến trúc căn chỉnh chỉ số MACD qua ba câu hỏi sau:

1. Tại sao `sma_series(&price, 14)` cho giá trị `Some` đầu tiên ở chỉ số `13`, trong khi `rsi_series(&price, 14)` lại giữ `out[13] == None` và chỉ cho `Some` từ chỉ số `14`?
2. Trong `macd_series(price, 12, 26, 9)`, chuyện gì xảy ra nếu một lập trình viên bỏ mảng `source_indices` và tính `macd_line` bằng cách điền `0.0` cho mọi vị trí `None` ở đầu (`0..25`), rồi chạy `ema_series(&macd_line, 9)`?
3. Nếu một chiến lược sử dụng tín hiệu giao cắt `RSI(14)` kết hợp `MACD(12, 26, 9)` trên `35` cây nến đầu tiên của một mã cổ phiếu mới lên sàn, tại sao cần kiểm tra cả điều kiện mồi EMA lẫn số phiên làm ấm?

- **Phân tích**:
  1. Vì `sma` dùng trực tiếp giá trị mức giá `price[i]`: `14` phần tử đầu tiên nằm ở chỉ số `0..=13`, nên ngay tại chỉ số `13` đã đủ `14` giá. Ngược lại, `rsi_series` dùng **hiệu số thay đổi giá** `price[i] - price[i - 1]`. Một cửa sổ `14` hiệu số đầu tiên cần `i = 1, 2, ..., 14` — đòi hỏi `15` mức giá (`0..=14`), nên chỉ số đầu tiên có đủ `14` hiệu số là `14`.
  2. Điền `0.0` nhân tạo cho `25` phần tử đầu (`0..25`) sẽ làm `ema_series(&macd_line, 9)` khởi tạo đường `signal` bằng `SMA` của `9` số `0.0` ở chỉ số `8`! Sai số `0.0` giả này tiếp tục lan truyền qua đường đệ quy EMA tới tận vùng `i = 25..40`, làm méo hoàn toàn `signal` và `histogram` ngay lúc MACD vừa bắt đầu hợp lệ!
  3. Tại nến `i = 33`, `MACD(12, 26, 9)` mới bắt đầu cho giá trị `Some` đầu tiên — tức trên `35` cây nến (`0..=34`), bạn chỉ có vẻn vẹn `2` điểm `MACD` hợp lệ (`i = 33, 34`), trong đó đường `EMA(26)` mới chạy được `9` bước từ hạt giống SMA đầu tiên nên vẫn mang ảnh hưởng mạnh của các phiên mở sàn. Tương tự, `RSI(14)` mới đi qua `20` bước làm mượt Wilder ($\alpha = 1/14$). Nếu dùng ngay ở phiên `34` mà không đợi giai đoạn ổn định, tín hiệu sẽ nhạy quá mức với giá trị mồi.
</details>

---

### 5. Dải Bollinger, Kẹp Phương sai & Sự thật Phủ định Giả định Chuẩn 95%

**Dải Bollinger (*Bollinger Bands*)** đo vị trí tương đối của giá so với dải biến động cục bộ xung quanh đường trung bình `SMA(period)`:

$$\text{middle} = \text{SMA}_n, \qquad \sigma = \sqrt{\max\!\left(0,\; \frac{1}{n} \sum_{i=t-n+1}^{t} (p_i - \text{middle})^2\right)}, \qquad \text{upper/lower} = \text{middle} \pm k \cdot \sigma$$

Hàm `bollinger` cùng hai phương thức trên `BollingerBands` minh họa ba kỹ năng kỹ nghệ phần mềm tinh tế:

1. **Độ lệch chuẩn tổng thể (`/ n`) thay vì độ lệch chuẩn mẫu (`/ (n - 1)`)**: Quy ước chuẩn của John Bollinger sử dụng mẫu số `period` (`n`), không dùng hiệu chỉnh Bessel `n - 1`. Khi đối chiếu phần mềm với bộ thư viện chuẩn khác, chỉ một sai khác giữa `n` và `n - 1` ở cửa sổ `n = 20` làm độ rộng dải chênh lệch tới $\sqrt{20/19} \approx 2,6\%$.
2. **Rào chắn `var.max(0.0).sqrt()` chống `NaN` từ sai số IEEE 754**: Khi cả `20` mức giá trong cửa sổ bằng nhau tuyệt đối hoặc gần như bằng nhau, tổng bình phương độ lệch `(x - middle).powi(2)` có thể tiến về `0`, nhưng do lỗi làm tròn dấu phẩy động ở giá trị trung bình hoặc các biến thể tính nhanh $\mathbb{E}[X^2] - (\mathbb{E}[X])^2$, phương sai tính ra đôi khi rơi nhẹ xuống **`-1e-16`**. Gọi `.sqrt()` lên số âm trả ngay `f64::NAN`, làm sập mọi phép so sánh điều kiện phía sau! Gọi `.max(0.0).sqrt()` triệt tiêu vĩnh viễn lỗi biên này.
3. **Chuẩn hóa vị trí giá với `percent_b` và `bandwidth`**: Thay vì so sánh giá thô với hai dải, `%B = (price - lower) / (upper - lower)` nén vị trí giá về thang chuẩn hóa (`0,0` tại dải dưới, `0,5` tại đường giữa, `1,0` tại dải trên, `> 1,0` khi phá đỉnh), còn `bandwidth = (upper - lower) / middle` đo mức độ "thắt cổ chai" (*squeeze*) của biến động trước khi bứt phá; cả hai hàm đều kiểm tra `< 1e-12` ở mẫu số để trả giá trị an toàn (`0.5` và `0.0`) khi giá đi ngang tuyệt đối.

Về mặt thống kê tài chính, **sai lầm phổ biến nhất về dải Bollinger** là suy diễn: *"Theo quy tắc phân phối chuẩn, $95\%$ giá trị nằm trong $\mu \pm 2\sigma$, nên giá chạm dải trên là chắc chắn sẽ quay đầu."* Lập luận này sụp đổ vì **hai lý do độc lập**:
- **Thứ nhất — Chuỗi giá không độc lập (*Autocorrelation / Random Walk*)**: Ngay cả khi bước thay đổi giá $\Delta p_t$ hoàn toàn độc lập và có biên bị chặn đều trong $[-100, +100]$ tick như hàm `gen_candle` (tức **hoàn toàn không có đuôi béo**), mức giá $p_t = \sum \Delta p_k$ là tích lũy của các bước đi ngẫu nhiên! Giá trị mới nhất $p_t$ đóng góp lớn vào chính vị trí mép của cửa sổ `20` phiên gần nhất. Chạy trực tiếp `code/ch82/src/main.rs` chứng minh thực nghiệm con số **`65 / 480 = 13,5%`** số phiên đóng cửa vượt ra ngoài dải `2σ` — cao gần gấp ba lần ngưỡng `5%` của phân phối chuẩn!
- **Thứ hai — Lợi suất thị trường thật có đuôi béo (*Fat Tails*)**: Trong thực tế, các sự kiện sốc tin tức, bán giải chấp dây chuyền và mất thanh khoản làm tần suất xuất hiện biến động `3σ`–`6σ` cao hơn gấp hàng trăm lần dự đoán của đường cong hình chuông. Giá hoàn toàn có thể "đi dọc theo dải trên hoặc dải dưới" (*walking the band*) suốt hàng chục phiên liên tiếp trong một xu hướng mạnh.

---

### 6. True Range, ATR & Định cỡ Vị thế Nghịch biến Biến động

Nếu dải Bollinger đo độ phân tán quanh trung bình giá đóng cửa mà bỏ qua diễn biến trong phiên, thì **Biên độ thật trung bình (*ATR — Average True Range*)** đo toàn bộ năng lượng dao động thực sự của thị trường bao gồm cả **khoảng nhảy giá qua đêm (*overnight gap*)**. Hàm `true_range(curr: &Candle, prev: Option<&Candle>) -> Price` tính giá trị lớn nhất trong ba khoảng cách số nguyên:

$$\text{TR}_t = \max\Big(\text{high}_t - \text{low}_t,\; \lvert \text{high}_t - \text{close}_{t-1} \rvert,\; \lvert \text{low}_t - \text{close}_{t-1} \rvert\Big)$$

Hình dung phiên hôm trước cổ phiếu đóng cửa ở `100`, sáng hôm sau ra tin xấu mở cửa nhảy xuống `70` rồi dao động hẹp cả ngày trong vùng `68..73`. Nếu chỉ nhìn `high - low = 5`, thị trường trông có vẻ êm ả; nhưng hai vế sau `|high - prev.close| = 27` và `|low - prev.close| = 32` bắt trọn toàn bộ cú sốc `32` đơn vị giá xảy ra giữa hai phiên đóng–mở cửa! (Với cây nến đầu tiên `prev = None`, `true_range` tự nhiên rút về `curr.high - curr.low`.) Sau khi có chuỗi `TR`, `atr_series` mồi giá trị tại `period - 1` bằng trung bình cộng `period` nến đầu rồi áp dụng làm mượt Wilder tương tự RSI.

Ứng dụng đắt giá nhất của ATR không nằm ở việc đoán hướng giá (ATR vô hướng, luôn dương!) mà ở **định cỡ vị thế cân bằng rủi ro (*Volatility-Parity Position Sizing*)** trong `atr_position_size`:

$$\text{position\_size} = \left\lfloor \frac{\text{risk\_capital}}{\text{ATR} \times \text{stop\_atr\_multiple}} \right\rfloor$$

Giả sử bạn giới hạn mức thua lỗ tối đa cho mỗi giao dịch là `100.000` tick (`risk_capital`) và đặt lệnh cắt lỗ cách giá vào `2 × ATR` (`stop_atr_multiple = 2.0`):
- Với mã cổ phiếu êm dịu có `ATR = 20` tick, rủi ro mỗi cổ phiếu là `40` tick $\implies$ hệ thống cho phép mua **`2.500`** đơn vị.
- Với mã cổ phiếu giật mạnh có `ATR = 200` tick (dao động gấp `10` lần), rủi ro mỗi cổ phiếu là `400` tick $\implies$ hệ thống tự động co khối lượng mua xuống đúng **`250`** đơn vị (ít đi `10` lần), giữ nguyên số tiền rủi ro danh mục không đổi bất kể chế độ thị trường! Và nếu `atr * stop_atr_multiple < 1e-9` (dữ liệu lỗi hoặc thị trường đóng băng), hàm trả về **`0`** thay vì chia cho `0` hoặc bùng nổ vị thế vô hạn.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết của bạn về thống kê dải Bollinger, khoảng nhảy giá trong True Range và định cỡ vị thế ATR qua ba câu hỏi sau:

1. Tại sao trong `bollinger`, dòng `let sd = var.max(0.0).sqrt();` phải kẹp `.max(0.0)` trước `.sqrt()`, dù về mặt toán học biểu thức `(x - middle).powi(2)` luôn không âm?
2. Khi mô phỏng một tài sản vừa trải qua tin sáp nhập qua đêm: phiên trước đóng ở `100`, phiên nay mở ở `128`, đỉnh `130`, đáy `125`, đóng `129`. Tính chính xác giá trị `curr.range()` so với `true_range(&curr, Some(&prev))` và giải thích hệ quả nếu bạn dùng `curr.range()` để ước lượng rủi ro cắt lỗ.
3. Trong `atr_position_size(100_000, atr, 2.0)`, tại sao hàm trả `i64` (cắt phần thập phân xuống) thay vì làm tròn lên hay trả `f64`, và điều gì xảy ra nếu `atr == 0.0` mà quên kiểm tra `risk_per_unit < 1e-9`?

- **Phân tích**:
  1. Nếu mọi giá trong cửa sổ bằng nhau (hoặc khi tính bằng công thức biến đổi khác), sai số biểu diễn `f64` khiến `middle` lệch vài `ULP` hoặc tổng bình phương tích lũy tròn xuống giá trị âm cực nhỏ như `-1e-16` trong các phép tính tối ưu; mặt khác `.max(0.0)` còn bảo vệ chống lỗi biên nếu đầu vào chứa nhiễu làm tròn âm từ tầng tính trước. Không kẹp `0.0` sẽ làm `.sqrt()` trả ra `f64::NAN`, khiến mọi so sánh `price > upper` và `price < lower` đều im lặng trả về `false`!
  2. `curr.range() = 130 - 125 = 5` tick, trong khi `true_range` bằng `max(5, |130 - 100|, |125 - 100|) = 30` tick — lớn gấp **sáu lần**! Nếu dùng `range()`, thuật toán định cỡ vị thế sẽ tưởng mã này biến động siêu thấp và bơm vị thế lớn gấp sáu lần mức an toàn ngay sau một cú nhảy giá mạnh.
  3. Khối lượng giao dịch hợp đồng/cổ phiếu thực tế thường là số nguyên lô/đơn vị, và phép ép `as i64` (cắt xuống về `0` với số dương) bảo đảm số tiền rủi ro thực tế `size * risk_per_unit <= risk_capital` (làm tròn lên sẽ vượt trần rủi ro cho phép). Nếu `atr == 0.0` mà không chặn `< 1e-9`, phép chia `100_000.0 / 0.0` cho `f64::INFINITY`, và trong Rust ép `f64::INFINITY as i64` sẽ bão hòa về **`i64::MAX`** (`9,22 × 10^18` cổ phiếu!) — một thảm họa định cỡ vị thế nếu đẩy thẳng ra sàn!
</details>

---

### 7. Đối chiếu Liên ngôn ngữ (`C/C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực *Effective Rust*

Khi triển khai hạ tầng phân tích kỹ thuật phục vụ cả nghiên cứu chiến lược lẫn kiểm định lịch sử hàng triệu nến, bốn hệ sinh thái ngôn ngữ phổ biến có những đánh đổi rất rõ ràng:

| Tiêu chí kỹ thuật | `C / C++` | `Python` (`pandas` / `TA-Lib`) | `Go` | `Rust 2024` (`ch82`) |
|---|---|---|---|---|
| **Chống nhìn trộm tương lai** | Phải tự kỷ luật với con trỏ thô; truyền nhầm `arr + n` vượt biên gây *Undefined Behavior* | Dễ rò rỉ tương lai âm thầm qua `center=True`, `bfill()`, `shift(-1)`, chuẩn hóa toàn cột `df['close'].max()` | Lát cắt `[]float64` giúp cắt tiền tố `p[:i+1]`, nhưng thiếu cơ chế biểu diễn khuyết kiểu tĩnh | Lát cắt bất biến `&price[..=i]` khóa cứng ranh giới bộ nhớ; bất biến cắt ngắn chạy thẳng trong `cargo test` |
| **Biểu diễn giai đoạn làm ấm** | Phải quy ước giá trị ma (`-1.0`, `NAN`) hoặc mảng cờ `bool` tách rời dễ quên kiểm tra | Điền `float('nan')` lan truyền im lặng qua phép toán mà không báo lỗi lúc biên dịch | Không có `Option<T>`; thường dùng `math.NaN()` hoặc kiểu bao tự chế dễ bỏ sót nhánh | **`Vec<Option<f64>>`** cùng độ dài đầu vào: trình biên dịch buộc xử lý `None` tường minh trước khi đọc số |
| **Biểu diễn giá OHLCV** | Thường trộn `double` với `int64_t`; lỗi tràn số nguyên có dấu là UB | Mặc định dùng `float64` (`f64`) toàn bộ làm mất độ chính xác tick ở quy mô lớn | Dễ nhầm `float64` cho cả giá tick lẫn khối lượng; thiếu phương thức gắn liền kiểu `Price` | `Price = i64` cho OHLCV & `true_range`; chỉ đổi `f64` ở ranh giới chỉ báo, nhân chéo `is_doji` không chia |
| **Tốc độ quét & Đóng băng GC** | Tốc độ tối đa trên CPU, nhưng lỗi chỉ số `t - n` âm thầm đọc rác hoặc sập | Nhanh ở hàm C-vector hóa (`TA-Lib`), chậm `50–100×` ở vòng lặp chiến lược phức tạp | Tốt, nhưng cấp phát nhiều slice tạm đè lên GC gây gai độ trễ ở tập dữ liệu lớn | Tốc độ ngang C++, không GC, cấu trúc `Candle` `48` byte thân thiện cache, `checked_sub` an toàn |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Rút ngắn mảng kết quả hoặc điền `0.0` vào giai đoạn làm ấm**:
   - ❌ **Đối mẫu**: Trả về `Vec<f64>` chỉ gồm `len - period + 1` phần tử hoặc gán `0.0` cho `period - 1` phần tử đầu — chỉ một bước ghép sai chỉ số sẽ đẩy tín hiệu dịch sớm sang quá khứ hoặc kích hoạt lệnh giả tại ngày đầu chuỗi.
   - ✅ **Chuẩn mực**: Luôn trả `Vec<Option<T>>` có `out.len() == input.len()`, giữ `None` tại các nến chưa đủ dữ liệu và chỉ xuất `Some(...)` từ đúng chỉ số khởi động hợp lệ (`period - 1` cho SMA/EMA/ATR, `period` cho RSI, `slow + signal - 2` cho MACD).
2. **Dùng dấu phẩy động chia trực tiếp cho biên độ nến hoặc độ rộng dải**:
   - ❌ **Đối mẫu**: Viết `candle.body() as f64 / candle.range() as f64 <= 0.05` hoặc `(price - lower) / (upper - lower)` mà không chặn mẫu số gần `0` — gặp nến không biến động (`high == low`) hoặc dải phẳng sẽ sinh `NaN` lan truyền khắp đường ống.
   - ✅ **Chuẩn mực**: Dùng phép nhân chéo số nguyên `body * 10_000 <= range * threshold_bps` kèm nhánh riêng `range == 0` trong `is_doji`, và chặn ngưỡng `1e-12` (cùng `.max(0.0).sqrt()` cho phương sai) ở mọi phép chia `f64`.
3. **Truyền toàn bộ mảng giá `Vec<f64>` hoặc đột biến chỉ số âm thủ công `i - period`**:
   - ❌ **Đối mẫu**: Nhận `Vec<f64>` theo giá trị (chiếm quyền sở hữu vô cớ) hoặc dùng `i - 2` trên `usize` trong vòng lặp từ `0` — kích hoạt `E0382` khi tái dùng dữ liệu hoặc *panic* tràn dưới lúc chạy ở bản debug.
   - ✅ **Chuẩn mực**: Luôn mượn lát cắt bất biến `&[f64]` / `&[Candle]`, dùng `&price[..=i]` để khóa ranh giới nhân quả, và dùng `.checked_sub(...)` hoặc rào kiểm tra `if period == 0 || price.len() < period` ngay đầu hàm.
4. **Tính thống kê chuẩn hóa trên toàn bộ chuỗi dữ liệu lịch sử**:
   - ❌ **Đối mẫu**: Chia giá cho `max_price` toàn cục hoặc dùng dữ liệu từ `i + lookback` để xác nhận đỉnh/đáy ngay tại `i` mà không cộng độ trễ xác nhận.
   - ✅ **Chuẩn mực**: Mọi chỉ báo phải thuần túy trên cửa sổ quá khứ và vượt qua bài kiểm thử bất biến cắt ngắn `ind(&series[..=t])[t] == ind(&series)[t]` cho mọi `t`.
5. **Giao dịch độc lập bằng một chỉ báo đơn lẻ và bỏ qua ma sát thị trường**:
   - ❌ **Đối mẫu**: Thấy `RSI > 70` là bán khống ngay hoặc thấy `MACD` cắt là đảo chiều liên tục bất chấp phí giao dịch, hoặc tin rằng giá sẽ luôn quay đầu tại dải Bollinger `2σ`.
   - ✅ **Chuẩn mực**: Kết hợp bộ lọc xu hướng/động lượng với ngưỡng xác nhận bối cảnh, dùng ATR định cỡ vị thế nghịch biến biến động, và đưa mọi tín hiệu qua bộ kiểm định chống nhìn trộm có trượt giá và phí như ở [Chương 69](./chuong_69.md).

---

## Mã nguồn minh họa & Thí nghiệm từng bước

Thay vì đổ toàn bộ hơn một nghìn dòng mã nguồn vào một khối dài khó theo dõi, năm thí nghiệm độc lập dưới đây bóc tách từng tầng của crate [code/ch82/src/main.rs](./code/ch82/src/main.rs) thành các chương trình Rust 2024 thuần `std` ngắn gọn. Bạn có thể đọc và chạy từng thí nghiệm để kiểm chứng trực tiếp từng bất biến trước khi khảo sát kiến trúc đầy đủ của crate `ch82`.

### Thí nghiệm 1: Nến OHLCV Số nguyên (`Price = i64`), Cổng Hợp lệ & Mẫu hình Nhân chéo

Thí nghiệm đầu tiên xác minh kích thước `48` byte của `Candle`, khả năng phát hiện nến dữ liệu lỗi (`high < low`, `low == 0`), tính đối xứng giữa `Hammer` và `ShootingStar`, an toàn chia cho `0` của `is_doji` khi `range == 0`, và tính bất biến không nhìn trước tương lai của `detect_pattern` khi dùng `checked_sub(2)`.

```rust
use std::mem::size_of;

type Price = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Candle {
    timestamp: u64,
    open: Price,
    high: Price,
    low: Price,
    close: Price,
    volume: u64,
}

impl Candle {
    fn body(&self) -> Price { (self.close - self.open).abs() }
    fn range(&self) -> Price { self.high - self.low }
    fn upper_wick(&self) -> Price { self.high - self.open.max(self.close) }
    fn lower_wick(&self) -> Price { self.open.min(self.close) - self.low }
    fn is_bullish(&self) -> bool { self.close > self.open }
    fn is_bearish(&self) -> bool { self.close < self.open }
    fn is_valid(&self) -> bool {
        self.high >= self.low && self.high >= self.open && self.high >= self.close
            && self.low <= self.open && self.low <= self.close && self.low > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pattern { Doji, Hammer, ShootingStar, BullishEngulfing, NoPattern }

fn is_doji(c: &Candle, threshold_bps: i64) -> bool {
    c.range() == 0 || c.body() * 10_000 <= c.range() * threshold_bps
}

fn is_hammer(c: &Candle) -> bool {
    c.range() > 0 && c.body() > 0 && c.lower_wick() >= c.body() * 2 && c.upper_wick() <= c.body()
}

fn is_shooting_star(c: &Candle) -> bool {
    c.range() > 0 && c.body() > 0 && c.upper_wick() >= c.body() * 2 && c.lower_wick() <= c.body()
}

fn detect_pattern(history: &[Candle]) -> Pattern {
    let Some(curr) = history.last() else { return Pattern::NoPattern; };
    if let Some(prev) = history.len().checked_sub(2).map(|i| &history[i])
        && prev.is_bearish() && curr.is_bullish()
        && curr.close >= prev.open && curr.open <= prev.close && curr.body() > prev.body()
    {
        return Pattern::BullishEngulfing;
    }
    if is_doji(curr, 500) { return Pattern::Doji; }
    if is_hammer(curr) { return Pattern::Hammer; }
    if is_shooting_star(curr) { return Pattern::ShootingStar; }
    Pattern::NoPattern
}

fn main() {
    assert_eq!(size_of::<Candle>(), 48);
    let flat_doji = Candle { timestamp: 0, open: 100, high: 100, low: 100, close: 100, volume: 0 };
    let hammer = Candle { timestamp: 1, open: 108, high: 112, low: 90, close: 111, volume: 500 };
    let star = Candle { timestamp: 2, open: 91, high: 112, low: 90, close: 94, volume: 500 };
    let bad = Candle { timestamp: 3, open: 100, high: 95, low: 98, close: 99, volume: 10 };

    assert!(flat_doji.is_valid() && !bad.is_valid());
    assert_eq!(detect_pattern(&[flat_doji]), Pattern::Doji);
    assert_eq!(detect_pattern(&[hammer]), Pattern::Hammer);
    assert_eq!(detect_pattern(&[star]), Pattern::ShootingStar);

    let prev_bear = Candle { timestamp: 4, open: 110, high: 112, low: 98, close: 100, volume: 800 };
    let engulf = Candle { timestamp: 5, open: 99, high: 116, low: 98, close: 115, volume: 1200 };
    assert_eq!(detect_pattern(&[prev_bear, engulf]), Pattern::BullishEngulfing);
    println!("Thí nghiệm 1 OK: sizeof(Candle) = {}B, phát hiện mẫu hình sạch và an toàn!", size_of::<Candle>());
}
```

### Thí nghiệm 2: `SMA`, `EMA`, `WMA` & Bài kiểm thử Bắt bẫy Nhìn trộm Tương lai

Thí nghiệm thứ hai đối chiếu độ nhạy giữa `SMA`, `EMA` và `WMA` trên một bước nhảy giá từ `100` lên `200`, đồng thời cài một hàm **bị lỗi nhìn trộm tương lai** (`leaky_normalized`) dùng `max` toàn chuỗi để chứng minh bài kiểm thử cắt ngắn tại `t` lập tức vạch trần lỗi sai mà backtest thông thường không thấy.

```rust
fn sma(price: &[f64], period: usize) -> Option<f64> {
    if period == 0 || price.len() < period { return None; }
    Some(price[price.len() - period..].iter().sum::<f64>() / period as f64)
}

fn sma_series(price: &[f64], period: usize) -> Vec<Option<f64>> {
    (0..price.len()).map(|i| sma(&price[..=i], period)).collect()
}

fn ema_series(price: &[f64], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; price.len()];
    if period == 0 || price.len() < period { return out; }
    let alpha = 2.0 / (period as f64 + 1.0);
    let mut e = price[..period].iter().sum::<f64>() / period as f64;
    out[period - 1] = Some(e);
    for i in period..price.len() {
        e = price[i] * alpha + e * (1.0 - alpha);
        out[i] = Some(e);
    }
    out
}

fn wma(price: &[f64], period: usize) -> Option<f64> {
    if period == 0 || price.len() < period { return None; }
    let total_w = (period * (period + 1) / 2) as f64;
    Some(
        price[price.len() - period..].iter().enumerate()
            .map(|(i, &x)| x * (i + 1) as f64).sum::<f64>() / total_w,
    )
}

// ❌ HÀM LỖI: chuẩn hóa bằng đỉnh toàn cục → biết trước tương lai!
fn leaky_normalized(price: &[f64]) -> Vec<f64> {
    let global_max = price.iter().copied().fold(0.0f64, f64::max);
    price.iter().map(|&p| p / global_max).collect()
}

fn main() {
    let mut price = vec![100.0; 25];
    price.extend(vec![200.0; 10]); // nhảy bậc tại chỉ số 25
    let s = sma_series(&price, 10);
    let e = ema_series(&price, 10);
    let w = wma(&price[..=28], 10).unwrap();

    // 4 phiên sau cú nhảy: WMA và EMA bám sát giá mới nhanh hơn SMA
    assert!(e[28].unwrap() > s[28].unwrap());
    assert!(w > s[28].unwrap());

    // Kiểm tra vàng chống nhìn trộm tại t = 20 (trước cú nhảy lên 200)
    let t = 20;
    assert_eq!(sma_series(&price[..=t], 10)[t], s[t]);
    assert_eq!(ema_series(&price[..=t], 10)[t], e[t]);
    assert_ne!(
        leaky_normalized(&price[..=t])[t],
        leaky_normalized(&price)[t],
        "hàm chuẩn hóa toàn cục BẮT BUỘC phải bị phát hiện sai lệch tại t!"
    );
    println!("Thí nghiệm 2 OK: SMA={:.1}, EMA={:.1}, WMA={:.1}; bẫy look-ahead bị bắt tại t={t}!",
        s[28].unwrap(), e[28].unwrap(), w);
}
```

### Thí nghiệm 3: Làm mượt Wilder cho `RSI` & Căn chỉnh `source_indices` trong `MACD`

Thí nghiệm thứ ba minh họa rào chắn chia cho `0` của `RSI` trên ba chế độ (tăng đều `= 100`, giảm đều `= 0`, đi ngang `= 50`), xác nhận chỉ số khởi động `period` của RSI so với `slow + signal - 2` của `MACD`, và tái hiện cơ chế ánh xạ chỉ số qua `source_indices`.

```rust
fn ema_series(price: &[f64], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; price.len()];
    if period == 0 || price.len() < period { return out; }
    let alpha = 2.0 / (period as f64 + 1.0);
    let mut e = price[..period].iter().sum::<f64>() / period as f64;
    out[period - 1] = Some(e);
    for i in period..price.len() {
        e = price[i] * alpha + e * (1.0 - alpha);
        out[i] = Some(e);
    }
    out
}

fn from_up_down(up: f64, down: f64) -> f64 {
    if down < 1e-12 {
        return if up < 1e-12 { 50.0 } else { 100.0 };
    }
    100.0 - 100.0 / (1.0 + up / down)
}

fn rsi_series(price: &[f64], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; price.len()];
    if period == 0 || price.len() <= period { return out; }
    let (mut up_avg, mut down_avg) = (0.0, 0.0);
    for i in 1..=period {
        let d = price[i] - price[i - 1];
        if d > 0.0 { up_avg += d; } else { down_avg += -d; }
    }
    up_avg /= period as f64;
    down_avg /= period as f64;
    out[period] = Some(from_up_down(up_avg, down_avg));
    for i in (period + 1)..price.len() {
        let d = price[i] - price[i - 1];
        let (g, l) = if d > 0.0 { (d, 0.0) } else { (0.0, -d) };
        up_avg = (up_avg * (period - 1) as f64 + g) / period as f64;
        down_avg = (down_avg * (period - 1) as f64 + l) / period as f64;
        out[i] = Some(from_up_down(up_avg, down_avg));
    }
    out
}

#[derive(Debug, Clone, Copy)]
struct MacdVal { macd: f64, signal: f64, hist: f64 }

fn macd_series(price: &[f64], fast: usize, slow: usize, signal: usize) -> Vec<Option<MacdVal>> {
    let mut out = vec![None; price.len()];
    if slow == 0 || price.len() < slow { return out; }
    let (ef, es) = (ema_series(price, fast), ema_series(price, slow));
    let (mut line, mut idx) = (Vec::new(), Vec::new());
    for i in 0..price.len() {
        if let (Some(a), Some(b)) = (ef[i], es[i]) {
            line.push(a - b);
            idx.push(i);
        }
    }
    let sig = ema_series(&line, signal);
    for (k, &i) in idx.iter().enumerate() {
        if let Some(s) = sig[k] {
            out[i] = Some(MacdVal { macd: line[k], signal: s, hist: line[k] - s });
        }
    }
    out
}

fn main() {
    let rally: Vec<f64> = (1..=50).map(|i| i as f64 * 100.0).collect();
    let selloff: Vec<f64> = (1..=50).rev().map(|i| i as f64 * 100.0).collect();
    let flat = vec![100.0; 50];

    let r_up = rsi_series(&rally, 14);
    assert!(r_up[13].is_none() && r_up[14].is_some());
    assert!((r_up[49].unwrap() - 100.0).abs() < 1e-6);
    assert!(rsi_series(&selloff, 14)[49].unwrap() < 1e-6);
    assert!((rsi_series(&flat, 14)[49].unwrap() - 50.0).abs() < 1e-9);

    let m = macd_series(&rally, 12, 26, 9);
    assert!(m[32].is_none() && m[33].is_some()); // 33 = 26 + 9 - 2
    let last = m[49].unwrap();
    assert!(last.macd > 0.0 && (last.hist - (last.macd - last.signal)).abs() < 1e-9);
    println!("Thí nghiệm 3 OK: RSI warmup=14, MACD(12,26,9) warmup=33 (macd={:.2}, sig={:.2}, hist={:.2})",
        last.macd, last.signal, last.hist);
}
```

### Thí nghiệm 4: Dải Bollinger, Kẹp Phương sai & Thí nghiệm Phá ngưỡng `2σ`

Thí nghiệm thứ tư kiểm chứng độ lệch chuẩn tổng thể `/ n`, `bandwidth`, `%B`, khả năng chống `NaN` trên chuỗi đi ngang, và tái hiện trực tiếp con số thực nghiệm **`13,5%`** (`65 / 480`) phiên vượt dải `2σ` trên dữ liệu bước ngẫu nhiên phân phối đều không có đuôi béo.

```rust
#[derive(Debug, Clone, Copy)]
struct Bands { upper: f64, middle: f64, lower: f64 }

impl Bands {
    fn bandwidth(&self) -> f64 {
        if self.middle.abs() < 1e-12 { 0.0 } else { (self.upper - self.lower) / self.middle }
    }
    fn percent_b(&self, p: f64) -> f64 {
        let d = self.upper - self.lower;
        if d.abs() < 1e-12 { 0.5 } else { (p - self.lower) / d }
    }
}

fn bollinger(price: &[f64], period: usize, k: f64) -> Option<Bands> {
    if period == 0 || price.len() < period { return None; }
    let w = &price[price.len() - period..];
    let mid = w.iter().sum::<f64>() / period as f64;
    let var = w.iter().map(|x| (x - mid).powi(2)).sum::<f64>() / period as f64;
    let sd = var.max(0.0).sqrt();
    Some(Bands { upper: mid + k * sd, middle: mid, lower: mid - k * sd })
}

fn gen_closes(n: usize, mut s: u64) -> Vec<f64> {
    let mut price = 10_000i64;
    (0..n).map(|_| {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let step = ((s >> 33) % 201) as i64 - 100;
        price = (price + step).max(100);
        price as f64
    }).collect()
}

fn main() {
    let flat = vec![100.0; 25];
    let fb = bollinger(&flat, 20, 2.0).unwrap();
    assert_eq!(fb.bandwidth(), 0.0);
    assert_eq!(fb.percent_b(100.0), 0.5);

    let price = gen_closes(500, 2024);
    let outside = (20..price.len()).filter(|&i| {
        let b = bollinger(&price[..=i], 20, 2.0).unwrap();
        price[i] > b.upper || price[i] < b.lower
    }).count();
    let pct = outside as f64 * 100.0 / (price.len() - 20) as f64;
    assert!(pct > 10.0, "bước ngẫu nhiên vượt dải 2σ nhiều hơn hẳn 5% lý thuyết!");
    println!("Thí nghiệm 4 OK: {outside}/480 ({pct:.1}%) phiên vượt dải 2σ (vượt xa chuẩn 5%)!");
}
```

### Thí nghiệm 5: Khoảng nhảy qua đêm trong `True Range`, ATR & Định cỡ Vị thế

Thí nghiệm cuối cùng tách riêng tình huống khoảng nhảy qua đêm (`curr.range() = 5` so với `true_range = 30`) và kiểm chứng mối quan hệ nghịch biến giữa biến động ATR và số lượng mua tối đa giữ nguyên tiền rủi ro mỗi lệnh.

```rust
struct Bar { high: i64, low: i64, close: i64 }

fn true_range(curr: &Bar, prev: Option<&Bar>) -> i64 {
    match prev {
        None => curr.high - curr.low,
        Some(p) => (curr.high - curr.low)
            .max((curr.high - p.close).abs())
            .max((curr.low - p.close).abs()),
    }
}

fn atr_series(bars: &[Bar], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; bars.len()];
    if period == 0 || bars.len() < period { return out; }
    let tr: Vec<f64> = bars.iter().enumerate()
        .map(|(i, b)| true_range(b, i.checked_sub(1).map(|j| &bars[j])) as f64).collect();
    let mut a = tr[..period].iter().sum::<f64>() / period as f64;
    out[period - 1] = Some(a);
    for i in period..bars.len() {
        a = (a * (period - 1) as f64 + tr[i]) / period as f64;
        out[i] = Some(a);
    }
    out
}

fn atr_position_size(risk_capital: i64, atr: f64, stop_mult: f64) -> i64 {
    let risk_per_unit = atr * stop_mult;
    if risk_per_unit < 1e-9 { 0 } else { (risk_capital as f64 / risk_per_unit) as i64 }
}

fn main() {
    let prev = Bar { high: 105, low: 95, close: 100 };
    let gap_up = Bar { high: 130, low: 125, close: 129 };
    assert_eq!(gap_up.high - gap_up.low, 5);
    assert_eq!(true_range(&gap_up, Some(&prev)), 30);

    let bars: Vec<Bar> = (0..20).map(|i| Bar {
        high: 10_000 + (i % 3) * 40 + 50,
        low: 10_000 + (i % 3) * 40 - 50,
        close: 10_000 + (i % 3) * 40,
    }).collect();
    let atr = atr_series(&bars, 14)[19].unwrap();
    assert!(atr > 100.0);
    assert_eq!(atr_position_size(100_000, 20.0, 2.0), 2_500);
    assert_eq!(atr_position_size(100_000, 200.0, 2.0), 250);
    assert_eq!(atr_position_size(100_000, 0.0, 2.0), 0);
    println!("Thí nghiệm 5 OK: gap TR=30, ATR={atr:.1}, sizing 20→2500 và 200→250!");
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch82/src/main.rs](./code/ch82/src/main.rs))**: Triển khai đầy đủ cả tám tầng phân tích kỹ thuật bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài, không dùng `#[allow(dead_code)]`, tất định 100%) kèm **`37` bài kiểm thử đơn vị**. Bạn có thể chạy minh họa tổng hợp qua `cargo run -p ch82`, chạy toàn bộ kiểm thử bằng `cargo test -p ch82`, hoặc biên dịch kiểm thử độc lập bằng `rustc --edition 2024 --test -D warnings code/ch82/src/main.rs`.

### Giải phẫu Kiến trúc Crate `ch82` & Bất biến Kỹ thuật

Tệp [code/ch82/src/main.rs](./code/ch82/src/main.rs) tổ chức tám nhóm cấu trúc và hàm thuần túy theo đường ống một chiều khép kín:

1. **Tầng Nến OHLCV (`Price`, `Candle`)**: Định danh giá bằng số nguyên tick `i64`, cung cấp `body`, `range`, `upper_wick`, `lower_wick`, `is_bullish`, `is_bearish` và cổng `is_valid` (`3` test: tính hình học, phát hiện nến hỏng, kiểm chứng toàn bộ nến sinh ra đều hợp lệ).
2. **Tầng Mẫu hình Nến (`Pattern`, `is_doji`, `is_hammer`, `is_shooting_star`, `is_bullish_engulfing`, `is_bearish_engulfing`, `detect_pattern`)**: Khử hoàn toàn phép chia khi nhận diện Doji, dùng `checked_sub(2)` tránh lỗi chỉ số và kiểm chứng bất biến không nhìn trước tương lai (`6` test).
3. **Tầng Trung bình động (`sma`, `sma_series`, `ema_series`, `wma`)**: Bảo toàn độ dài chuỗi bằng `Vec<Option<f64>>`, mồi EMA theo chuẩn `SMA(period)`, kiểm chứng hội tụ trên chuỗi phẳng và độ nhạy trên cú nhảy bậc (`6` test).
4. **Tầng RSI (`rsi_series`, `from_up_down`)**: Làm mượt kiểu Wilder ($\alpha = 1/n$), khóa chặt biên `[0, 100]` kể cả khi thị trường tăng/giảm một chiều hoặc đứng im (`5` test).
5. **Tầng MACD (`MacdValue`, `macd_series`)**: Ánh xạ `macd_line` qua `source_indices` để giữ nguyên trục thời gian và kiểm chứng dấu dương/âm theo xu hướng (`4` test).
6. **Tầng Bollinger (`BollingerBands`, `bollinger`)**: Dùng độ lệch chuẩn tổng thể, kẹp phương sai không âm, tính `bandwidth` và `percent_b` an toàn trên dải rỗng (`4` test).
7. **Tầng Biến động & Định cỡ Vị thế (`true_range`, `atr_series`, `atr_position_size`)**: Bắt khoảng nhảy qua đêm bằng ba nhánh `true_range`, làm mượt Wilder và điều chỉnh cỡ lệnh nghịch biến theo ATR (`7` test).
8. **Tầng Sinh dữ liệu & Kiểm thử Chống nhìn trộm Toàn diện (`gen_candle`, `close_price`, `no_indicator_peeks_at_the_future`)**: LCG 64-bit tất định với hạt giống `2024`, chứng minh đồng thời cả `6` chỉ báo (`sma_series`, `ema_series`, `rsi_series`, `atr_series`, `macd_series`, `bollinger`) cho giá trị giống hệt nhau khi cắt ngắn dữ liệu tại `i = 200` (`2` test tổng hợp).

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi chuyển đổi mã phân tích kỹ thuật từ Python/NumPy sang hệ thống kiểu tĩnh chặt chẽ của Rust 2024, các lỗi biên dịch và lỗi số học dưới đây là phổ biến nhất:

| Mã lỗi / Triệu chứng | Thông báo mẫu từ `rustc` / Runtime | Nguyên nhân trong phân tích kỹ thuật | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0308`** | ``expected `&[f64]`, found `&Vec<i64>` `` | Truyền thẳng mảng giá tick `Price` (`i64`) vào hàm chỉ báo nhận `&[f64]` như `sma` hoặc `ema_series`. | Quy đổi qua hàm `close_price(&candle)` hoặc ánh xạ tường minh `.map(\|n\| n.close as f64)` tại biên. |
| **`E0369`** | ``cannot add `Option<f64>` to `Option<f64>` `` | Cộng trừ trực tiếp hai giá trị lấy từ chuỗi chỉ báo `Vec<Option<f64>>` (ví dụ `ema_fast[i] - ema_slow[i]`). | Khớp cặp bằng `if let (Some(a), Some(b)) = (ema_fast[i], ema_slow[i])`, hoặc dùng `?` trong hàm trả `Option`. |
| **`E0599`** | ``no method named `sqrt` found for type `i64` `` | Gọi `.sqrt()` hoặc hàm toán học dấu phẩy động trực tiếp lên giá trị `Price` (`i64`) khi tính độ lệch chuẩn hay khoảng cách. | Ép sang `f64` trước khi tính căn bậc hai: `(var as f64).max(0.0).sqrt()`. |
| **`E0382`** | ``use of moved value: `prices` `` | Định nghĩa hàm chỉ báo nhận `Vec<f64>` theo giá trị thay vì mượn lát cắt `&[f64]`, khiến lần gọi thứ hai bị từ chối. | Đổi chữ ký hàm sang nhận lát cắt bất biến `&[f64]` (hoặc `&[Candle]`) để chia sẻ đọc không sao chép. |
| **`E0502`** | ``cannot borrow `*series` as mutable because it is also borrowed as immutable`` | Giữ tham chiếu `&f64` lấy từ `series.last()` trong khi gọi `series.push(...)` để cập nhật chuỗi trực tuyến. | Sao chép giá trị `f64` (`Copy`) ra biến cục bộ rồi mới gọi `.push()`, hoặc tách khối đọc trước khối ghi. |
| *Hoảng loạn `underflow`* | `attempt to subtract with overflow` (bản debug) | Viết `history.len() - 2` hay `t - period` khi đang ở những nến đầu chuỗi (`t < period`). | Dùng `checked_sub(...)` hoặc đặt rào bảo vệ `if period == 0 || len < period { return ... }`. |
| *Trượt bất biến nhân quả* | Test cắt ngắn `ind(&p[..=t])[t] != ind(&p)[t]` | Chuẩn hóa bằng `max/min` toàn chuỗi, điền khuyết hai chiều hoặc lọc bỏ `None` bằng `.flatten()` làm lệch chỉ số. | Mọi tính toán tại `i` chỉ đọc `&p[..=i]` và luôn giữ nguyên độ dài `Vec<Option<T>>`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi cố tình vi phạm ba quy tắc kiểu cơ bản trong đoạn mã tính chỉ báo — truyền `&Vec<i64>` vào `&[f64]` (`E0308`), cộng trực tiếp hai `Option<f64>` (`E0369`), và gọi `.sqrt()` lên `i64` (`E0599`) — trình biên dịch dừng ngay tại pha kiểm tra kiểu:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Type Check — dùng `rust,ignore` để minh họa):
fn sma_slice(data: &[f64], n: usize) -> Option<f64> {
    if data.len() < n { None } else { Some(data[data.len() - n..].iter().sum::<f64>() / n as f64) }
}

fn main() {
    let ticks: Vec<i64> = vec![10_000, 10_100, 10_200];
    let _bad_type = sma_slice(&ticks, 2);

    let _sum_opt = sma_slice(&[100.0, 101.0], 2) + sma_slice(&[100.0, 101.0], 2);

    let variance_ticks: i64 = 144;
    let _sd = variance_ticks.sqrt();
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024 --crate-type bin --emit=metadata`:

```text
error[E0308]: mismatched types
  --> /tmp/ch82_err_demo.rs:15:31
   |
15 |     let _bad_type = sma_slice(&ticks, 2);
   |                     --------- ^^^^^^ expected `&[f64]`, found `&Vec<i64>`
   |                     |
   |                     arguments to this function are incorrect
   |
   = note: expected reference `&[f64]`
              found reference `&Vec<i64>`
note: function defined here
  --> /tmp/ch82_err_demo.rs:5:4
   |
 5 | fn sma_slice(data: &[f64], n: usize) -> Option<f64> {
   |    ^^^^^^^^^ ------------

error[E0369]: cannot add `Option<f64>` to `Option<f64>`
   --> /tmp/ch82_err_demo.rs:17:50
    |
 17 | ... = sma_slice(&[100.0, 101.0], 2) + sma_slice(&[100.0, 101.0], 2);
    |       ----------------------------- ^ ----------------------------- Option<f64>
    |       |
    |       Option<f64>
    |
note: `Option<f64>` does not implement `Add`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/core/src/option.rs:598:1
    |
598 | pub enum Option<T> {
    | ^^^^^^^^^^^^^^^^^^ `Option<f64>` is defined in another crate

error[E0599]: no method named `sqrt` found for type `i64` in the current scope
  --> /tmp/ch82_err_demo.rs:20:30
   |
20 |     let _sd = variance_ticks.sqrt();
   |                              ^^^^
   |
help: there is a method `isqrt` with a similar name
   |
20 |     let _sd = variance_ticks.isqrt();
   |                              +

error: aborting due to 3 previous errors
```

Sau khi sửa các lỗi kiểu để tiến vào pha **Borrow Checker**, đoạn mã dưới đây minh họa hai lỗi sở hữu rất hay gặp khi viết chỉ báo luồng (*streaming*): giữ tham chiếu đọc `last` khi mở rộng `Vec` (`E0502`), và chiếm quyền sở hữu `Vec<f64>` trong hàm `sma_owned` (`E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Borrow Checker):
fn sma_owned(data: Vec<f64>, n: usize) -> Option<f64> {
    if data.len() < n { None } else { Some(data[data.len() - n..].iter().sum::<f64>() / n as f64) }
}

fn naive_update(series: &mut Vec<f64>) {
    if let Some(last) = series.last() {
        series.push(*last + 1.0);
        let _ = last;
    }
}

fn main() {
    let prices = vec![100.0, 101.0, 102.0];
    let _s1 = sma_owned(prices, 2);
    let _s2 = sma_owned(prices, 3);

    let mut s = vec![100.0];
    naive_update(&mut s);
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `*series` as mutable because it is also borrowed as immutable
 --> /tmp/ch82_borrow_demo.rs:7:9
  |
6 |     if let Some(last) = series.last() {
  |                         ------ immutable borrow occurs here
7 |         series.push(*last + 1.0);
  |         ^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
8 |         let _ = last;
  |                 ---- immutable borrow later used here

error[E0382]: use of moved value: `prices`
  --> /tmp/ch82_borrow_demo.rs:15:25
   |
13 |     let prices = vec![100.0, 101.0, 102.0];
   |         ------ move occurs because `prices` has type `Vec<f64>`, which does not implement the `Copy` trait
14 |     let _s1 = sma_owned(prices, 2);
   |                         ------ value moved here
15 |     let _s2 = sma_owned(prices, 3);
   |                         ^^^^^^ value used here after move
   |
note: consider changing this parameter type in function `sma_owned` to borrow instead if owning the value isn't necessary
  --> /tmp/ch82_borrow_demo.rs:1:20
   |
 1 | fn sma_owned(data: Vec<f64>, n: usize) -> Option<f64> {
   |    ---------       ^^^^^^^^ this parameter takes ownership of the value
   |    |
   |    in this function
help: consider cloning the value if the performance cost is acceptable
   |
14 |     let _s1 = sma_owned(prices.clone(), 2);
   |                               ++++++++

error: aborting due to 2 previous errors
```

Hãy chú ý lời gợi ý trực tiếp ở dòng `note:` của `rustc` cho `E0382`: *"consider changing this parameter type in function `sma_owned` to borrow instead if owning the value isn't necessary"*. Đừng làm theo mẹo chữa cháy `.clone()` — hãy sửa chữ ký thành `data: &[f64]` như toàn bộ API trong `code/ch82/src/main.rs`!

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 điểm cốt lõi cần ghi nhớ

1. **Nhìn trộm tương lai là lỗi đắt giá nhất trong kiểm định định lượng**: Mọi chỉ báo hợp lệ phải vượt qua bài kiểm tra cắt ngắn nhân quả `ind(&series[..=t])[t] == ind(&series)[t]` và trả về `Vec<Option<T>>` cùng độ dài đầu vào để ngăn lệch chỉ số thời gian.
2. **Dữ liệu nến phải dùng số nguyên tick và được xác thực trước khi tính toán**: Lưu OHLCV bằng `Price = i64`, loại bỏ nến lỗi bằng `is_valid()`, và dùng phép nhân chéo `body * 10_000 <= range * threshold_bps` trong `is_doji` để tránh cả sai số `f64` lẫn phép chia cho `0`.
3. **Cách khởi tạo EMA và kiểu làm mượt quyết định giá trị đầu chuỗi**: `ch82` mồi EMA bằng `SMA(period)`, làm mượt RSI/ATR theo công thức Wilder ($\alpha = 1/n$), và ánh xạ `source_indices` để giữ thẳng hàng thời gian khi tính EMA kép trong MACD (`slow + signal - 2`).
4. **Dải Bollinger `2σ` không giữ 95% giá trị trên chuỗi giá thật**: Vì giá là một bước ngẫu nhiên có tương quan nối tiếp chứ không phải các mẫu độc lập phân phối chuẩn (kèm thêm đuôi béo ngoài thực tế), ngay cả dữ liệu giả lập phân phối đều cũng vượt dải `2σ` tới `13,5%` số phiên.
5. **True Range bắt khoảng nhảy qua đêm và ATR chuẩn hóa rủi ro danh mục**: Ba vế của `true_range` đo trọn cú nhảy giữa hai phiên, giúp `atr_position_size` tự động co khối lượng lệnh tỷ lệ nghịch với biến động để giữ cố định rủi ro tiền tệ.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — VWAP theo phiên & Đo chất lượng thực thi `session_vwap`, `execution_quality_bps`)**:
   Sử dụng cấu trúc `Candle` của crate `ch82`:
   - Viết `pub fn session_vwap(candles: &[Candle], session_starts: &[bool]) -> Vec<Option<f64>>`: tại mỗi nến `i`, nếu `session_starts.get(i).copied().unwrap_or(false)` đúng thì đặt lại tổng tích lũy về `0`, cộng dồn `typical_price * volume` (với `typical_price = (high + low + close) as f64 / 3.0`) và trả về `Some(sum_pv / sum_v)` nếu `sum_v > 0.0`, ngược lại trả `None`.
   - Viết `pub fn execution_quality_bps(exec_price: f64, vwap: f64, is_buy: bool) -> f64` tính chênh lệch thực thi theo phần vạn (*bps*), dương nghĩa là mua rẻ hơn hoặc bán đắt hơn VWAP (trả `0.0` nếu `vwap <= 0.0`).
   - Viết `#[test]` và `fn main()` xác minh chức năng đặt lại đầu phiên và bất biến không nhìn trộm tương lai khi cắt ngắn mảng.

2. **Bài tập 2 (Trung bình — Phát hiện phân kỳ chống nhìn trộm `find_divergence`)**:
   Sử dụng `rsi_series`, `gen_candle`, `close_price` của crate `ch82`:
   - Định nghĩa `pub enum DivergenceKind { Bullish, Bearish }` và `pub struct Divergence { pub kind: DivergenceKind, pub start_index: usize, pub end_index: usize, pub confirmed_at: usize }`.
   - Viết hàm tìm cực trị cục bộ `extremes(price: &[f64], lookback: usize, peak: bool) -> Vec<usize>` chỉ công nhận một đỉnh/đáy tại `i` khi `i >= lookback` và `i + lookback < price.len()` (tức **chỉ được xác nhận vào thời điểm `confirmed_at = i + lookback`**!).
   - Viết `pub fn find_divergence(price: &[f64], indicator: &[Option<f64>], lookback: usize) -> Vec<Divergence>` phát hiện phân kỳ giảm (giá tạo đỉnh cao hơn, chỉ báo tạo đỉnh thấp hơn) và phân kỳ tăng (giá tạo đáy thấp hơn, chỉ báo tạo đáy cao hơn), gắn chính xác `confirmed_at = b + lookback`.
   - Viết `#[test]` và `fn main()` chứng minh tín hiệu phân kỳ không bao giờ xuất hiện trước khi đủ `lookback` nến xác nhận sau đỉnh/đáy thứ hai.

3. **Bài tập 3 (Nâng cao — Bộ lọc Kênh Donchian & Cắt lỗ Trượt theo ATR `donchian_atr_plans`)**:
   Sử dụng `Candle`, `Price`, `atr_series`, `atr_position_size`, `gen_candle` của crate `ch82`:
   - Định nghĩa `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum DonchianSide { LongBreakout, ShortBreakout, Neutral }` và `#[derive(Debug, Clone, Copy, PartialEq)] pub struct BreakoutPlan { pub side: DonchianSide, pub channel_high: Price, pub channel_low: Price, pub atr: f64, pub stop_distance: f64, pub position_size: i64 }`.
   - Cài đặt `pub fn donchian_atr_plans(candles: &[Candle], channel_period: usize, atr_period: usize, risk_capital: i64, stop_atr_multiple: f64) -> Vec<Option<BreakoutPlan>>`:
     - Trả `Vec<Option<BreakoutPlan>>` đúng bằng `candles.len()`.
     - Tại nến `i`, lấy ngưỡng kênh Donchian từ **`channel_period` nến ĐÃ ĐÓNG LIỀN TRƯỚC** (`&candles[i - channel_period .. i]`, yêu cầu `i >= channel_period` và `channel_period > 0`) — tuyệt đối không đưa `candles[i]` vào chính kênh kiểm tra phá vỡ của nó!
     - Kết hợp với `atr_series(candles, atr_period)[i]`: chỉ xuất `Some(BreakoutPlan)` khi cả kênh Donchian lẫn ATR đều sẵn sàng; phân loại `LongBreakout` khi `close > channel_high`, `ShortBreakout` khi `close < channel_low`, ngược lại `Neutral` (`position_size = 0`).
   - Viết `#[test]` và `fn main()` kiểm chứng không có bẫy tự bao hàm trong kênh Donchian, tính tỷ lệ nghịch của `position_size` với ATR, và bất biến cắt ngắn nhân quả tại mọi chỉ số `i`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy duyệt qua `candles.iter().enumerate()` với hai biến tích lũy `sum_pv: f64` và `sum_v: f64`. Khi `session_starts.get(i).copied().unwrap_or(false)` trả về `true`, đặt cả hai biến về `0.0` trước khi cộng giá trị của cây nến `i`. Vì vòng lặp đi từ trái sang phải và chỉ cộng dữ liệu từ chỉ số bắt đầu phiên tới `i`, phép cắt ngắn chuỗi tại bất kỳ `t` nào luôn giữ nguyên kết quả tại `t`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn session_vwap(candles: &[Candle], session_starts: &[bool]) -> Vec<Option<f64>> {
    let mut out = Vec::with_capacity(candles.len());
    let (mut sum_pv, mut sum_v) = (0.0f64, 0.0f64);

    for (i, c) in candles.iter().enumerate() {
        if session_starts.get(i).copied().unwrap_or(false) {
            sum_pv = 0.0; // phiên mới → đặt lại hoàn toàn tích lũy
            sum_v = 0.0;
        }
        // Giá điển hình (typical price) — chuẩn ngành cho VWAP
        let typical = (c.high + c.low + c.close) as f64 / 3.0;
        sum_pv += typical * c.volume as f64;
        sum_v += c.volume as f64;

        // Chỉ dùng dữ liệu tới i — không nhìn trộm
        out.push(if sum_v > 0.0 { Some(sum_pv / sum_v) } else { None });
    }
    out
}

/// Chênh lệch thực thi so với VWAP, tính bằng điểm cơ bản (bps).
/// Dương = thực thi tốt hơn chuẩn tham chiếu.
pub fn execution_quality_bps(exec_price: f64, vwap: f64, is_buy: bool) -> f64 {
    if vwap <= 0.0 {
        return 0.0;
    }
    let diff = if is_buy { vwap - exec_price } else { exec_price - vwap };
    diff / vwap * 10_000.0
}

#[test]
fn exercise_1_session_vwap_resets_and_is_causal() {
    let candles = vec![
        Candle { timestamp: 0, open: 100, high: 102, low: 98, close: 100, volume: 100 },
        Candle { timestamp: 1, open: 100, high: 112, low: 108, close: 110, volume: 300 },
        Candle { timestamp: 2, open: 200, high: 203, low: 197, close: 200, volume: 50 },
    ];
    let starts = vec![true, false, true];
    let vwap = session_vwap(&candles, &starts);
    assert!((vwap[0].unwrap() - 100.0).abs() < 1e-9);
    // Phiên 1 tích lũy: (100*100 + 110*300) / 400 = 107.5
    assert!((vwap[1].unwrap() - 107.5).abs() < 1e-9);
    // Phiên 2 đặt lại về 200.0
    assert!((vwap[2].unwrap() - 200.0).abs() < 1e-9);
    // Bất biến không nhìn trộm
    assert_eq!(session_vwap(&candles[..=1], &starts[..=1])[1], vwap[1]);
    assert!((execution_quality_bps(99.0, 100.0, true) - 100.0).abs() < 1e-9);
    assert_eq!(execution_quality_bps(99.0, 0.0, true), 0.0);
}

fn main() {
    let candles = gen_candle(100, 2024);
    let starts: Vec<bool> = (0..candles.len()).map(|i| i % 20 == 0).collect();
    let v = session_vwap(&candles, &starts);
    let last_vwap = v[99].unwrap();
    let exec_bps = execution_quality_bps(candles[99].close as f64, last_vwap, true);
    println!("Bài tập 1 hoàn tất: VWAP phiên cuối = {:.2}, chất lượng thực thi = {:.2} bps", last_vwap, exec_bps);
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Để tìm cực trị cục bộ với cửa sổ `lookback`, một chỉ số `i` chỉ đủ điều kiện nằm ở giữa khi `i >= lookback` và `i + lookback < price.len()`. Với mọi `k` trong `1..=lookback`, kiểm tra `price[i]` lớn hơn hẳn cả `price[i - k]` và `price[i + k]` (nếu tìm đỉnh) hoặc nhỏ hơn hẳn (nếu tìm đáy). Nhớ rằng thời điểm hợp lệ sớm nhất mà chiến lược thực tế biết được cực trị ở `b` là **`b + lookback`**, chứ không phải `b`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum DivergenceKind {
    Bullish,
    Bearish,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Divergence {
    pub kind: DivergenceKind,
    pub start_index: usize,
    pub end_index: usize,
    pub confirmed_at: usize,
}

/// Cực trị cục bộ chỉ được XÁC NHẬN sau `lookback` phiên — nên nó chỉ "tồn tại"
/// từ chỉ số `i + lookback` trở đi. Đây là rào chắn chống nhìn trộm.
fn extremes(price: &[f64], lookback: usize, peak: bool) -> Vec<usize> {
    let mut out = Vec::new();
    if lookback == 0 || price.len() < 2 * lookback + 1 {
        return out;
    }
    for i in lookback..(price.len() - lookback) {
        let beats = |j: usize| {
            if peak {
                price[i] > price[j]
            } else {
                price[i] < price[j]
            }
        };
        if (1..=lookback).all(|k| beats(i - k) && beats(i + k)) {
            out.push(i);
        }
    }
    out
}

pub fn find_divergence(
    price: &[f64],
    indicator: &[Option<f64>],
    lookback: usize,
) -> Vec<Divergence> {
    let mut out = Vec::new();
    for (peak, kind) in [(true, DivergenceKind::Bearish), (false, DivergenceKind::Bullish)] {
        for w in extremes(price, lookback, peak).windows(2) {
            let (a, b) = (w[0], w[1]);
            let (ia, ib) = match (indicator.get(a), indicator.get(b)) {
                (Some(Some(x)), Some(Some(y))) => (*x, *y),
                _ => continue,
            };
            let diverges = if peak {
                price[b] > price[a] && ib < ia
            } else {
                price[b] < price[a] && ib > ia
            };
            if diverges {
                out.push(Divergence {
                    kind,
                    start_index: a,
                    end_index: b,
                    confirmed_at: b + lookback,
                });
            }
        }
    }
    out
}

#[test]
fn exercise_2_divergence_confirmation_respects_causality() {
    // Tạo hai đỉnh giá tăng (120 -> 130) nhưng chỉ báo giảm (80 -> 65)
    let price = vec![
        100.0, 110.0, 120.0, 110.0, 100.0, // đỉnh 1 tại i=2 (120)
        105.0, 115.0, 130.0, 115.0, 105.0, // đỉnh 2 tại i=7 (130), xác nhận tại 7+2 = 9
    ];
    let indicator: Vec<Option<f64>> = vec![
        Some(60.0), Some(70.0), Some(80.0), Some(70.0), Some(60.0),
        Some(55.0), Some(60.0), Some(65.0), Some(58.0), Some(50.0),
    ];
    let lookback = 2;
    let divs = find_divergence(&price, &indicator, lookback);
    assert_eq!(divs.len(), 1);
    assert_eq!(divs[0].kind, DivergenceKind::Bearish);
    assert_eq!(divs[0].start_index, 2);
    assert_eq!(divs[0].end_index, 7);
    assert_eq!(divs[0].confirmed_at, 9);

    // Nếu cắt cụt tại i=8 (chỉ mới có 1 nến sau đỉnh 2) → CHƯA thể xác nhận phân kỳ!
    assert!(find_divergence(&price[..=8], &indicator[..=8], lookback).is_empty());
}

fn main() {
    let price = close_price(&gen_candle(500, 2024));
    let rsi = rsi_series(&price, 14);
    let divs = find_divergence(&price, &rsi, 3);
    println!("Bài tập 2 hoàn tất: tìm thấy {} phân kỳ RSI trên 500 nến (xác nhận trễ 3 phiên).", divs.len());
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Tính sẵn `let atrs = atr_series(candles, atr_period);`. Ở mỗi chỉ số `i`, chỉ khi `channel_period > 0 && i >= channel_period` mới lấy lát cắt `&candles[i - channel_period .. i]` (lưu ý dùng `.. i`, **không dùng `..= i`**!). Tìm `channel_high` bằng `.map(|c| c.high).max()` và `channel_low` bằng `.map(|c| c.low).min()`. Khi khớp thêm `Some(atr) = atrs[i]`, kiểm tra `candles[i].close > channel_high` cho `LongBreakout` và `candles[i].close < channel_low` cho `ShortBreakout`, rồi tính cỡ vị thế bằng `atr_position_size(risk_capital, atr, stop_atr_multiple)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DonchianSide {
    LongBreakout,
    ShortBreakout,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreakoutPlan {
    pub side: DonchianSide,
    pub channel_high: Price,
    pub channel_low: Price,
    pub atr: f64,
    pub stop_distance: f64,
    pub position_size: i64,
}

pub fn donchian_atr_plans(
    candles: &[Candle],
    channel_period: usize,
    atr_period: usize,
    risk_capital: i64,
    stop_atr_multiple: f64,
) -> Vec<Option<BreakoutPlan>> {
    let mut out = vec![None; candles.len()];
    if channel_period == 0 || atr_period == 0 || candles.len() <= channel_period {
        return out;
    }
    let atrs = atr_series(candles, atr_period);
    for i in channel_period..candles.len() {
        let Some(atr) = atrs[i] else { continue; };
        // Quan trọng: chỉ dùng `channel_period` nến ĐÃ ĐÓNG trước `i` (`..i`),
        // tuyệt đối không đưa `candles[i]` vào ngưỡng phá vỡ của chính nó!
        let prior = &candles[i - channel_period..i];
        let channel_high = prior.iter().map(|c| c.high).max().unwrap();
        let channel_low = prior.iter().map(|c| c.low).min().unwrap();
        let close = candles[i].close;

        let side = if close > channel_high {
            DonchianSide::LongBreakout
        } else if close < channel_low {
            DonchianSide::ShortBreakout
        } else {
            DonchianSide::Neutral
        };
        let stop_distance = atr * stop_atr_multiple;
        let position_size = if side == DonchianSide::Neutral {
            0
        } else {
            atr_position_size(risk_capital, atr, stop_atr_multiple)
        };
        out[i] = Some(BreakoutPlan {
            side,
            channel_high,
            channel_low,
            atr,
            stop_distance,
            position_size,
        });
    }
    out
}

#[test]
fn exercise_3_donchian_atr_is_causal_and_sizes_breakouts() {
    let mut candles = gen_candle(200, 2024);
    // Ép một cú phá vỡ tăng rõ rệt tại nến i = 50
    let prior_max = candles[30..50].iter().map(|c| c.high).max().unwrap();
    candles[50].high = prior_max + 200;
    candles[50].close = prior_max + 150;

    let plans = donchian_atr_plans(&candles, 20, 14, 100_000, 2.0);
    assert_eq!(plans.len(), candles.len());
    assert!(plans[19].is_none(), "chưa đủ 20 nến trước");

    let p50 = plans[50].unwrap();
    assert_eq!(p50.channel_high, prior_max);
    assert_eq!(p50.side, DonchianSide::LongBreakout);
    assert_eq!(p50.position_size, atr_position_size(100_000, p50.atr, 2.0));

    // Bất biến chống nhìn trộm: cắt ngắn tại nến i = 50 và i = 100 cho kết quả hệt nhau
    assert_eq!(donchian_atr_plans(&candles[..=50], 20, 14, 100_000, 2.0)[50], plans[50]);
    assert_eq!(donchian_atr_plans(&candles[..=100], 20, 14, 100_000, 2.0)[100], plans[100]);
}

fn main() {
    let candles = gen_candle(500, 2024);
    let plans = donchian_atr_plans(&candles, 20, 14, 100_000, 2.0);
    let longs = plans.iter().flatten().filter(|p| p.side == DonchianSide::LongBreakout).count();
    let shorts = plans.iter().flatten().filter(|p| p.side == DonchianSide::ShortBreakout).count();
    println!("Bài tập 3 hoàn tất: {longs} phá vỡ tăng, {shorts} phá vỡ giảm trên 500 nến.");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Fischer Black & Myron Scholes — *The Pricing of Options and Corporate Liabilities* (Journal of Political Economy 81(3), 1973) & John C. Hull — *Options, Futures, and Other Derivatives*.
2. Ernest P. Chan — *Algorithmic Trading: Winning Strategies and Their Rationale* (Wiley, 2013): Cointegration, ADF & Kalman Filter.
3. Marcos López de Prado — *Advances in Financial Machine Learning* (Wiley, 2018): Walk-Forward Analysis & anti-lookahead invariants.
