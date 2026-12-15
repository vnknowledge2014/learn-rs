# Chương 77: Chiến lược & Quản trị rủi ro — Cổng rủi ro, Tín hiệu & Định cỡ vị thế (Strategy & Risk Management)

## Giới thiệu & Mục tiêu học tập

Trong các bài kiểm định trên dữ liệu lịch sử, người ta thường dồn toàn bộ sự chú ý vào thuật toán dự báo giá để tối đa hoá lợi nhuận gộp. Thế nhưng trong lịch sử giao dịch điện tử thực tế, những thảm hoạ tài chính lớn nhất hiếm khi bắt nguồn từ việc một mô hình dự báo bị sai vài phần trăm; chúng hầu như luôn bùng phát khi **lớp kiểm soát rủi ro trước lệnh bị tắt, bị bỏ qua, hoặc vắng mặt hoàn toàn**.

Ngày 01 tháng 08 năm 2012, **Knight Capital Group** — nhà tạo lập thị trường chứng khoán lớn nhất nước Mỹ lúc bấy giờ — triển khai một bản cập nhật phần mềm lên tám máy chủ giao dịch. Một máy chủ trong số đó bỏ sót bản cập nhật mới và vô tình kích hoạt lại đoạn mã cũ tên là *Power Peg* (một thuật toán thử nghiệm dùng để dò thanh khoản đã bị loại bỏ từ nhiều năm trước, vốn tự động đặt lệnh theo chênh lệch giá mà không có cơ chế dừng khi tích luỹ vị thế). Trong đúng **`45` phút** mở cửa thị trường, đoạn mã lỗi đó đã phát đi hàng triệu lệnh mua cao bán thấp liên tục lên sàn NYSE, tích luỹ hàng tỷ USD vị thế ngoài ý muốn và gây ra khoản lỗ ròng **\$440 triệu USD** — xoá sạch lợi nhuận nhiều năm liền và đẩy công ty tới bờ vực phá sản chỉ trong một buổi sáng. Thảm hoạ Knight Capital không xảy ra vì thiếu kỹ sư giỏi, mà vì ba lỗ hổng kiến trúc chí mạng: **không có cổng rủi ro trước giao dịch (*pre-trade risk gate*) bất khả xâm phạm**, **không có công tắc ngắt tự động (*kill switch*) khi lỗ chạm trần**, và **không có cơ chế giới hạn tốc độ gửi lệnh (*rate limit*)** khi vòng lặp lỗi bắt đầu xả lệnh.

Bên cạnh sự cố vòng lặp phát lệnh không kiểm soát, các bàn giao dịch định lượng và giao dịch tần suất cao (HFT — *High-Frequency Trading*) còn đối mặt với ba nguồn rủi ro thầm lặng khác ngay trên đường nóng (*hot path*):

1. **Lỗi ngón tay béo (*Fat-Finger Errors*) & Nhầm lẫn đơn vị tick**: Chỉ một lỗi đánh máy hoặc một phép nhân sai hệ số biến mức giá đặt lệnh từ `8.400` thành `84.000` (lệch `900%`), hoặc từ khối lượng `100` thành `100.000`. Nếu lệnh không bị chặn tại trạm kiểm tra trước khi chạm tới card mạng, sàn giao dịch sẽ khớp ngay lập tức toàn bộ sổ lệnh đối ứng ở mức giá tồi tệ nhất.
2. **Ảo giác dòng tiền thay cho Giá vốn trung bình (*Average Cost Basis*)**: Nhiều hệ thống tự chế tính lãi lỗ bằng cách cộng trừ dòng tiền thu chi đơn thuần của từng giao dịch, hoặc xử lý sai trường hợp một lệnh lớn **đảo chiều vị thế vượt qua mốc `0`** (từ đang mua ròng chuyển sang bán khống). Hệ quả là giá vốn bị méo mó vĩnh viễn, dẫn đến trạng thái cổng rủi ro tưởng mình đang có lãi trong khi thực tế đã lỗ vượt trần ngày.
3. **Tin vào chiến lược hội tụ khi quan hệ cấu trúc đã gãy & Cược quá ngưỡng Kelly**: Trong giao dịch arbitrage thống kê theo cặp (*pairs trading*), hai cổ phiếu cùng ngành thường đồng biến trong điều kiện bình thường. Khi khoảng cách giữa chúng giãn bất thường ($2\sigma$), chiến lược mở vị thế kỳ vọng sự hồi quy về trung bình. Tuy nhiên, nếu một trong hai doanh nghiệp gặp biến cố cơ bản (sáp nhập, phá sản, thay đổi cấu trúc vốn), mối quan hệ đồng liên kết bị **gãy hẳn**. Một thuật toán thiếu ngưỡng cắt lỗ ($4\sigma$) sẽ tiếp tục giữ hoặc nhồi thêm lệnh cho tới khi cháy sạch vốn — điều từng góp phần hạ gục nhiều quỹ định lượng lớn. Tương tự, việc áp dụng công thức Kelly toàn phần (*full Kelly*) trong khi xác suất thắng thực tế luôn có sai số ước lượng sẽ đẩy tốc độ tăng trưởng dài hạn về `0` hoặc âm, kèm theo những cú sụt giảm (*drawdown*) tới `40%–50%` mà không nhà đầu tư nào đủ sức trụ lại để chờ về đích.

Chương này hoàn thiện tầng **Chiến lược và Quản trị rủi ro** — mảnh ghép thứ tư trong hệ sinh thái HFT của Chủ đề 23. Kiến thức trong chương kế thừa trực tiếp tư duy sổ lệnh và kế toán vị thế từ [Chương 69](./chuong_69.md), đường nóng không cấp phát và đo lường độ trễ ở [Chương 74](./chuong_74.md), dữ liệu sổ lệnh L2/L3 và vi giá ở [Chương 75](./chuong_75.md), cùng mô hình phát lại tất định theo đồng hồ ảo ở [Chương 76](./chuong_76.md). Ba lớp bảo vệ xây dựng tại đây trở thành đầu vào trực tiếp cho giao dịch trên thị trường phi tập trung ở [Chương 78](./chuong_78.md), tổng hợp thành mạch phần cứng trên FPGA ở [Chương 79](./chuong_79.md), phân tích chuỗi thời gian đồng liên kết ở [Chương 84](./chuong_84.md), và tích hợp thành động cơ giao dịch hoàn chỉnh ở [Chương 85](./chuong_85.md) (mọi thuật ngữ Việt–Anh được chuẩn hoá tại [Bảng thuật ngữ](./GLOSSARY.md)).

| Lớp kiến trúc | Thành phần trong `ch77` | Nhiệm vụ cốt lõi | Nguyên tắc thiết kế bất di bất dịch |
|---|---|---|---|
| **1. Cổng rủi ro trước lệnh** | `RiskGate`, `RiskLimits`, `RejectReason` | Chặn mọi lệnh bất thường trước khi rời máy chủ; theo dõi `cost_basis` và `realized_pnl` | Nằm trên đường nóng, không có cờ bỏ qua, thứ tự kiểm tra chặt chẽ, công tắc ngắt một chiều |
| **2. Tín hiệu & Arbitrage cặp** | `imbalance`, `micro_price`, `StatsWindow`, `PairArb` | Chuyển trạng thái sổ lệnh thành tín hiệu định hướng có tính giải thích; giao dịch hồi quy cặp | Tính trong $O(1)$ không quét lại cửa sổ; tính $z$ trước khi đẩy mẫu mới; luôn có ngưỡng cắt lỗ |
| **3. Định cỡ & Thước đo rủi ro** | `kelly_fraction`, `fractional_kelly`, `size_by_volatility`, `measure_risk` | Quyết định quy mô vốn cho mỗi lệnh và đo độ êm của đường vốn | Dùng Kelly phân đoạn ($\frac{1}{4}$–$\frac{1}{2}$), chặn đòn bẩy ngầm, đo sụt giảm từ đỉnh ngay trước đó |

Toàn bộ động cơ mẫu được cài đặt bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài, chạy tất định ngoại tuyến, kèm **`46` bài kiểm thử đơn vị**) trong crate [code/ch77/src/main.rs](./code/ch77/src/main.rs).

Mục tiêu học tập của chương này:
- Thiết kế cổng rủi ro trước lệnh trên đường nóng với thứ tự kiểm tra chặt chẽ và công tắc ngắt một chiều.
- Theo dõi giá vốn trung bình động và hạch toán lãi lỗ chính xác cho cả ca đảo chiều vị thế.
- Tính mất cân bằng sổ lệnh, vi giá trọng số ngược và điểm z trượt trong thời gian hằng số.
- Xây dựng chiến lược arbitrage cặp có ngưỡng cắt lỗ khi quan hệ đồng liên kết bị gãy.
- Áp dụng định cỡ Kelly phân đoạn, cân bằng biến động, sụt giảm tối đa và tỉ số Sharpe.

---

## Hình tượng hóa đời sống

Để nắm vững bản chất của cả ba lớp trong hệ thống chiến lược và quản trị rủi ro mà không bị sa vào công thức rời rạc, hãy hình dung chúng qua năm tình huống quen thuộc trong vận hành thực tế: **trạm kiểm soát an ninh một chiều**, **sổ kế toán kho hàng khi đảo chiều**, **hàng người xếp hàng mua vé và trọng lượng kéo giá**, **sợi dây thun nối hai chiếc xe chạy song song**, và **lái xe trên đường núi ở biên độ an toàn**.

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│  1. CỔNG RỦI RO TRƯỚC LỆNH = TRẠM KIỂM SOÁT MỘT CHIỀU KHÔNG CÓ LÀN VIP                   │
│                                                                                          │
│    Chiến lược ──► ┌──────────────────────────────────────┐ ──► Cáp mạng tới Sàn          │
│                   │ [1] Công tắc ngắt đang bật?          │                               │
│                   │ [2] Khối lượng <= 0?                 │                               │
│                   │ [3] Giá <= 0?                        │  KHÔNG CÓ cờ `skip_risk`      │
│                   │ [4] Ngón tay béo (lệch > 10%)?       │  KHÔNG CÓ "chế độ khẩn cấp"   │
│                   │ [5] Giá trị lệnh > hạn mức?          │                               │
│                   │ [6] |Vị thế sau lệnh| > trần?        │  Knight Capital 2012:         │
│                   │ [7] Lỗ đã chốt < -trần lỗ ngày?      │  mất 440 triệu USD / 45 phút  │
│                   │ [8] Tần suất 1 giây >= trần tốc độ?  │  vì thiếu đúng trạm này!      │
│                   └──────────────────────────────────────┘                               │
│                                                                                          │
│  2. GIÁ VỐN TRUNG BÌNH & ĐẢO CHIỀU = SỔ KHO KẾ TOÁN                                      │
│     • Mua 100 @ 8.000 + Mua 100 @ 9.000  ──► Tồn +200, giá vốn bình quân = 8.500 (PnL=0) │
│     • Bán 300 @ 8.800 (vượt qua mốc 0!):                                                 │
│       ├─ Đóng hết +200 cũ ──► Chốt lãi (8.800 - 8.500) × 200 = +60.000                   │
│       └─ Phần dư -100 là VỊ THẾ MỚI hoàn toàn với giá vốn mới = 8.800!                   │
│                                                                                          │
│  3. MẤT CÂN BẰNG & VI GIÁ = ĐẾM NGƯỜI XẾP HÀNG HAI BÊN QUẦY                              │
│     Mua 100.50 × 900  ██████████████████   (rất đông người chờ mua chưa được khớp)       │
│     Bán 100.52 × 100  ██                   (bên bán mỏng manh sắp bị quét sạch)          │
│     • Mất cân bằng = (900 - 100)/(900 + 100) = +0,80  (áp lực mua áp đảo)                │
│     • Vi giá = (100,50×100 + 100,52×900)/1000 = 100,518 (trọng số NGƯỢC đẩy giá lên!)    │
│                                                                                          │
│  4. ARBITRAGE CẶP = SỢI DÂY THUN NỐI HAI XE CHẠY CÙNG LÀN                                │
│     • Xe A và Xe B đi cạnh nhau. Khoảng cách giãn vừa (> 2σ) → đặt cược co lại.          │
│     • Khoảng cách giãn cực đoan (> 4σ) → DÂY THUN ĐÃ ĐỨT! Phải cắt lỗ ngay lập tức!      │
│                                                                                          │
│  5. KELLY PHÂN ĐOẠN & SỤT GIẢM = LÁI XE ĐƯỜNG NÚI KHÔNG ÔM CUA Ở GIỚI HẠN BÁM ĐƯỜNG      │
│     • Kelly toàn phần (f*): tốc độ toán học tối đa nhưng ước lượng nhầm p chút xíu       │
│       là lao sang vùng tăng trưởng âm; sụt 50% từ đỉnh xảy ra như cơm bữa.               │
│     • ¼ đến ½ Kelly: giữ phần lớn tốc độ tăng trưởng nhưng đường vốn êm để sống sót.     │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

Sợi chỉ đỏ nối liền năm hình ảnh trên nằm ở tính **bất đối xứng giữa lợi nhuận và thảm hoạ**: một tín hiệu tốt hoặc một hàm định cỡ xuất sắc chỉ đem lại lợi thế gia tăng vài điểm cơ bản qua hàng nghìn giao dịch, trong khi **chỉ một lần** để lọt lệnh ngón tay béo, một lần bỏ sót cập nhật giá vốn khi đảo chiều, hoặc một lần gỡ công tắc ngắt khi lỗ vẫn vượt trần đủ sức xoá sạch toàn bộ thành quả của nhiều năm. Vì vậy, thiết kế kiến trúc đúng đắn luôn đặt **cổng rủi ro không thể vượt qua** làm lớp gác cổng cuối cùng trước đường mạng, tách bạch hoàn toàn khỏi tầng phát sinh tín hiệu của chiến lược.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Cổng rủi ro trước giao dịch (`RiskGate`): Thứ tự lọc, Cửa sổ trượt & Công tắc ngắt một chiều

Trong hệ thống giao dịch điện tử, cổng rủi ro trước lệnh (*pre-trade risk gate*) là rào chắn cuối cùng nằm giữa chiến lược và kết nối ra sàn giao dịch. Quy tắc kiến trúc quan trọng nhất được phát biểu thẳng trong crate [code/ch77/src/main.rs](./code/ch77/src/main.rs): **cổng rủi ro không được phép có ngoại lệ, không có cờ `"bỏ qua kiểm tra cho nhanh"`, và không có `"chế độ khẩn cấp"`**. Để không một lập trình viên hay nhà giao dịch nào nảy sinh động cơ tắt cổng rủi ro để tiết kiệm thời gian phản hồi, bản thân hàm `RiskGate::check` phải chạy trong vài chục nanosecond với số lần cấp phát bộ nhớ trên đường nóng bằng `0` ở trạng thái ổn định.

#### Kiểu dữ liệu nguyên bản & Ý nghĩa của dấu trong vị thế

Ngay ở đầu crate `ch77`, giá và khối lượng được định nghĩa bằng bí danh kiểu số nguyên 64-bit có dấu:

```rust
pub type Price = i64;    // tick (ví dụ: 84,00 lưu thành 8_400)
pub type Quantity = i64; // số lượng cổ phiếu / hợp đồng
```

Tại sao không dùng `u64` cho `Quantity` hay `position` như trong sổ lệnh L2 ở [Chương 75](./chuong_75.md)? Ở sổ lệnh, khối lượng treo tại một mức giá luôn không âm. Ngược lại, ở tầng quản trị rủi ro và quản lý vị thế, **vị thế ròng (*net position*) có thể âm** (đang bán khống, *short*) hoặc đi xuyên qua `0` (đảo chiều từ mua sang bán). Nếu dùng `u64` rồi tính `position - quantity` khi bán vượt mức đang nắm giữ, Rust sẽ hoảng loạn (`attempt to subtract with overflow`) ở chế độ debug hoặc tràn vòng thành số khổng lồ $2^{64} - k$ ở chế độ release — biến một vị thế bán khống `-100` thành vị thế mua khổng lồ và làm tê liệt hoàn toàn bộ kiểm tra hạn mức! Khi dùng `i64` kết hợp phương thức `Side::sign(self) -> i64` (`Buy => 1`, `Sell => -1`), phép cập nhật vị thế trở nên hoàn toàn đối xứng và đồng nhất: `self.position + side.sign() * quantity`.

#### Thứ tự 8 chốt kiểm tra trong `RiskGate::check_inner`

Khi xây dựng chương này, một lỗi thiết kế tinh vi đã xuất hiện trên phiên bản đầu: kiểm tra **giá trị lệnh (`max_order_value`)** được đặt **trước** kiểm tra **trần vị thế (`max_position`)**, khiến nhiều kịch bản kiểm thử vị thế bị nhánh giá trị lệnh chặn đứng trước khi kịp chạm tới nhánh vị thế. Bài học hệ thống rất rõ: **khi một cổng chứa nhiều luật chặn nối tiếp, luật đứng trước sẽ che khuất luật đứng sau**. Điều này không chỉ ảnh hưởng tới độ phủ kiểm thử, mà còn chi phối trực tiếp nhật ký chẩn đoán vận hành (*production diagnostics*) — lý do từ chối trả về cho người vận hành có thể là một lỗi phụ nếu thứ tự kiểm tra sắp xếp tuỳ tiện.

Nguyên tắc sắp xếp chuẩn mực là: **nghiêm trọng nhất và rẻ nhất kiểm tra trước, đắt hơn kiểm tra sau**. Hàm `RiskGate::check_inner` thực thi đúng **8 chốt tuần tự** như sau:

1. **Chốt 1 — Công tắc ngắt khẩn cấp (`self.kill_switch`)**: Chỉ đọc đúng `1` byte `bool`. Nếu công tắc đã bật, trả ngay `Err(RejectReason::KillSwitchOn)` mà không tính bất kỳ phép nhân chia nào thêm. Công tắc này có tính **chốt một chiều (*latching*)**: chiến lược và chính `RiskGate` không bao giờ tự gỡ được nó; chỉ con người qua `operator_reset()` mới mở lại được.
2. **Chốt 2 — Khối lượng dương (`quantity <= 0`)**: Chặn `0` và số âm (`NonPositiveQuantity`) ngay từ đầu để tránh lệnh vô nghĩa hoặc làm đảo dấu phép nhân giá trị lệnh ở phía sau.
3. **Chốt 3 — Giá dương (`price <= 0`)**: Chặn mức giá không hợp lệ (`NonPositivePrice`).
4. **Chốt 4 — Chống ngón tay béo (*Fat-Finger Check*)**: Chỉ kích hoạt khi `reference_price > 0` (tránh chặn oan một mã chứng khoán mới niêm yết chưa có giá tham chiếu). Nếu độ lệch tương đối $\frac{\lvert \text{price} - \text{reference\_price} \rvert}{\text{reference\_price}} > \text{fat\_finger\_threshold}$ (mặc định `0,10` tức `10%`), trả về `RejectReason::FatFinger { price, reference, deviation_pct }`. Ví dụ gõ nhầm `84_000` khi giá tham chiếu là `8_400` tạo độ lệch `900%` và bị chặn tức thì.
5. **Chốt 5 — Giới hạn giá trị danh nghĩa từng lệnh (`value > max_order_value`)**: Tính `value = price * quantity` và so với trần `max_order_value` (`ExceedsOrderValue`). Chú ý rằng ở hệ thống thật với dải số lớn cực biên, có thể dùng `price.checked_mul(quantity)` để tránh tràn tích `i64` trước khi so sánh.
6. **Chốt 6 — Giới hạn vị thế ròng sau lệnh (`position_after.abs() > max_position`)**: Tính vị thế dự kiến `position_after = self.position + side.sign() * quantity` và kiểm tra $\lvert \text{position\_after} \rvert > \text{max\_position}$ (`ExceedsPosition`). Phép lấy trị tuyệt đối `.abs()` bảo vệ đồng đều cả chiều mua quá mức (`+501`) lẫn bán khống quá mức (`-501`). Quan trọng hơn: nếu vị thế đang ở `+400` (trần `500`), một lệnh **bán** `400` (`400 - 400 = 0`) hoặc bán `900` (`400 - 900 = -500`) đều **giảm hoặc nằm trong trần** nên được cho qua, không bị phạt oan!
7. **Chốt 7 — Giới hạn lỗ trong ngày (`self.realized_pnl < -self.limit.max_daily_loss`)**: Kiểm tra trực tiếp trên `realized_pnl`. Lưu ý một điểm tinh tế mà chương trình `main()` của `ch77` minh hoạ rất rõ: ngay cả khi người vận hành đã gọi `operator_reset()` để tắt `kill_switch`, nếu `realized_pnl` vẫn đang âm quá `-max_daily_loss` (chẳng hạn lỗ `20.000` so với trần `10.000`), thì mọi lệnh mới vẫn tiếp tục bị chặn bởi `ExceedsDailyLoss`! Muốn tiếp tục giao dịch, người vận hành bắt buộc phải điều chỉnh tăng hạn mức hoặc kết thúc phiên.
8. **Chốt 8 — Giới hạn tốc độ gửi lệnh theo cửa sổ trượt 1 giây (`ExceedsOrderRate`)**: Sử dụng `order_times: VecDeque<u64>` lưu dấu thời gian nanosecond của các lệnh đã **được thông qua** trong giây gần nhất. Vì sao chốt này đặt cuối cùng? Thứ nhất, đây là chốt duy nhất có thao tác vòng lặp `while` dọn phần tử cũ khỏi `VecDeque`. Thứ hai — và quan trọng hơn nhiều — **chỉ những lệnh vượt qua 7 chốt đầu tiên (`Ok(())`) mới được đẩy `now_ns` vào `order_times`** (ở hàm `check` bên ngoài `check_inner`)! Nhờ vậy, các lệnh bị chặn ở chốt 1–7 không làm ô nhiễm hạn ngạch tốc độ, và thời gian `now_ns` được truyền tường minh qua tham số thay vì gọi đồng hồ hệ thống `Instant::now()`, bảo toàn 100% **tính tất định** khi phát lại theo đồng hồ ảo ở [Chương 76](./chuong_76.md).

```text
DẤU VẾT THỰC THI & BỘ NHỚ `RiskGate` (`ch77`) — ĐƯỜNG ĐI LỆNH VÀ CỬA SỔ TRƯỢT `VecDeque<u64>`
──────────────────────────────────────────────────────────────────────────────────────────────────

  [Đầu vào] side, price, quantity, reference_price, now_ns: u64
     │
     ▼
  ┌──┴──────────────────────────────────────────────────────────────────────────────────────────┐
  │ 1. kill_switch == true?        ──► Err(KillSwitchOn)                                        │
  │ 2. quantity <= 0?              ──► Err(NonPositiveQuantity)                                 │
  │ 3. price <= 0?                 ──► Err(NonPositivePrice)                                    │
  │ 4. ref > 0 & |p-ref|/ref > 10%?──► Err(FatFinger)                                           │
  │ 5. price * qty > max_val?      ──► Err(ExceedsOrderValue)                                   │
  │ 6. |pos + sign*qty| > max_pos? ──► Err(ExceedsPosition)                                     │
  │ 7. realized_pnl < -max_loss?   ──► Err(ExceedsDailyLoss)                                    │
  │ 8. Dọn `order_times` (VecDeque) bằng `now_ns.saturating_sub(t) >= 1_000_000_000`:           │
  │                                                                                             │
  │    Trước dọn (now = 2_000_000_000 ns):                                                      │
  │      front ──► [ 900_000_000 | 1_000_000_000 | 1_500_000_000 | 1_800_000_000 ] ◄── back     │
  │                  └─ pop_front()  └─ pop_front()  (>= 1.000.000.000 ns trước)                │
  │    Sau dọn:  len = 2 < max_orders_per_second (5)                                            │
  │      front ──► [ 1_500_000_000 | 1_800_000_000 | 2_000_000_000 (push_back khi Ok) ]         │
  └─────────────────────────────────────────────────────────────────────────────────────────────┘
     │
     ├── Ok(()) ──► `orders_passed += 1`; `order_times.push_back(now_ns)`
     └── Err(e) ──► `orders_blocked += 1` (KHÔNG ghi vào `order_times`!)

  ⚠ BÀI HỌC GHÉP HỆ THỐNG ([Chương 85](./chuong_85.md)):
     Cổng rủi ro đơn lẻ ở đây kiểm tra trên `self.position` (đã khớp). Khi có độ trễ mạng 50 µs,
     3 lệnh nối tiếp đều thấy `position == 0` → cùng lọt qua rồi cùng khớp gây vượt trần 3×!
     Trong hệ thống phân tán nhiều bước bay, cần cộng thêm **khối lượng đang treo trên đường dây**
     như đã thiết kế ở Chương 76 & Chương 85.
```

---

### 2. Hạch toán Giá vốn Trung bình (`cost_basis`) & Ba Pha Chuyển Vị Thế

Một trong những sai lầm kinh điển nhất khi mới lập trình mô-đun quản trị rủi ro là nhầm lẫn giữa **dòng tiền (*cash flow*)** và **lãi/lỗ đã chốt (*realized PnL*)**. Nếu bạn bán `100` cổ phiếu ở giá `88,00`, tài khoản nhận về dòng tiền dương `+8.800,00`. Nhưng nếu trước đó bạn mua chính `100` cổ phiếu ấy ở giá `90,00`, thì giao dịch đóng lệnh vừa rồi thực chất tạo ra một khoản **lỗ `-200,00`**, chứ không phải lãi! Muốn phân biệt rạch ròi lãi hay lỗ ngay tại thời điểm khớp từng lệnh, `RiskGate` bắt buộc phải lưu giữ và cập nhật liên tục **giá vốn bình quân (`cost_basis: f64`)** của vị thế đang mở.

Hàm `RiskGate::record_fill(&mut self, side: Side, price: Price, quantity: Quantity)` tính delta có dấu `d = side.sign() * quantity`, lưu lại vị thế trước khớp `prev = self.position`, rồi phân tách thành đúng **ba trường hợp loại trừ lẫn nhau**:

#### Pha A: Mở mới hoặc mở rộng cùng chiều (`prev == 0 || prev.signum() == d.signum()`)

Khi vị thế đang bằng `0` (mở mới) hoặc lệnh mới cùng dấu với vị thế đang giữ (mua thêm khi đang mua ròng, hoặc bán thêm khi đang bán khống), **không có đơn vị nào được đóng lại**, nên `realized_pnl` giữ nguyên không đổi. Giá vốn mới là trung bình có trọng số theo khối lượng giữa lô cũ và lô mới:

$$\text{cost\_basis}_{\text{mới}} = \frac{\text{cost\_basis}_{\text{cũ}} \cdot \lvert \text{prev} \rvert + \text{price} \cdot \text{quantity}}{\lvert \text{prev} \rvert + \text{quantity}}$$

Ví dụ: mua `100` ở `8_000` (`cost_basis = 8_000.0`), sau đó mua thêm `100` ở `9_000`. Hệ thống cập nhật `position = 200`, `cost_basis = (8_000 * 100 + 9_000 * 100) / 200 = 8_500.0`, và `realized_pnl = 0`. Nếu `prev == 0`, số hạng đầu triệt tiêu về `0`, nên công thức gọn đẹp thành `price as f64` mà không cần tách nhánh riêng cho `prev == 0`!

#### Pha B: Đóng một phần hoặc đóng toàn bộ (`prev` và `d` trái dấu, không vượt qua `0`)

Khi lệnh ngược chiều với vị thế hiện tại, số lượng thực sự được đóng là `closed = quantity.min(prev.abs())`. Lãi/lỗ hiện thực hoá trên phần đóng được cộng dồn vào `realized_pnl`:

$$\Delta \text{PnL} = \left\lfloor (\text{price} - \text{cost\_basis}) \cdot \text{closed} \cdot \operatorname{signum}(\text{prev}) \right\rfloor$$

Hãy kiểm tra dấu của công thức này ở cả hai chiều:
- Nếu đang **mua ròng** (`prev > 0`, `signum = +1`): mua ở `8_000`, bán ở `8_500` $\implies (8\_500 - 8\_000) \cdot 100 \cdot (+1) = +50\_000$ (lãi).
- Nếu đang **bán khống** (`prev < 0`, `signum = -1`): bán khống ở `9_000`, mua lại rẻ hơn ở `8_500` $\implies (8\_500 - 9\_000) \cdot 100 \cdot (-1) = (-500) \cdot 100 \cdot (-1) = +50\_000$ (lãi).

Sau khi cập nhật `self.position = prev + d`: nếu đóng sạch về `self.position == 0`, ta **bắt buộc đặt lại `self.cost_basis = 0.0`** để không mang rác giá vốn sang vòng giao dịch tiếp theo. Còn nếu mới chỉ đóng một phần (cùng dấu với `prev`), giá vốn trung bình của phần còn lại **giữ nguyên không đổi**!

#### Pha C: Đảo chiều vượt qua mốc `0` (`self.position != 0 && self.position.signum() != prev.signum()`)

Đây chính là chỗ hay bị cài đặt sai nhất trong mọi thư viện kế toán vị thế. Giả sử bạn đang giữ `+100` cổ phiếu mua ở `8_000`, rồi bán một lệnh `300` cổ phiếu ở `8_500`. Nếu xử lý như "đóng bớt thông thường", giá vốn bị tính nhầm hoặc bị đặt về `0.0`, làm sai lệch toàn bộ phép tính lãi lỗ ở mọi giao dịch sau đó. Thực chất, lệnh `300` phải được tách làm hai nửa nguyên tử:
- `closed = 300.min(100) = 100` cổ phiếu dùng để **đóng sạch** vị thế mua cũ, chốt lãi `+50_000` dựa trên `cost_basis = 8_000.0`.
- `200` cổ phiếu dư (`self.position = -200`) cấu thành một **vị thế bán khống hoàn toàn mới**, mở tại chính mức giá vừa khớp: `self.cost_basis = 8_500.0`!

Ngay sau ba pha hạch toán, `record_fill` kiểm tra bất biến tự vệ cuối cùng: nếu `self.realized_pnl < -self.limit.max_daily_loss`, cổng lập tức bật `self.kill_switch = true`. Cổng tự khoá mình ngay tại khoảnh khắc lệnh khớp ghi nhận khoản lỗ chạm trần, không chờ tới lượt lệnh tiếp theo mới phản ứng.

```text
DẤU VẾT TRẠNG THÁI `RiskGate::record_fill` QUA BA PHA (BÌNH QUÂN → ĐẢO CHIỀU → TỰ NGẮT)
──────────────────────────────────────────────────────────────────────────────────────────
Lệnh khớp                    | Pha xử lý        | position | cost_basis | realized_pnl | killed
─────────────────────────────┼──────────────────┼──────────┼────────────┼──────────────┼───────
Khởi tạo (max_loss = 30_000) | —                |        0 |        0.0 |            0 | false
1. Buy   100 @ 8_000         | Mở mới (Pha A)   |     +100 |    8_000.0 |            0 | false
2. Buy   100 @ 9_000         | Mở thêm (Pha A)  |     +200 |    8_500.0 |            0 | false
3. Sell  300 @ 8_800         | Đảo chiều (C):   |     -100 |    8_800.0 |      +60_000 | false
   ├─ đóng 200 vs 8_500      |  (8800-8500)*200 |          |            |              |
   └─ mở mới -100 @ 8_800    |  cost_basis=8800 |          |            |              |
4. Buy   200 @ 9_800         | Đảo chiều (C):   |     +100 |    9_800.0 |      -40_000 | true!
   ├─ đóng -100 vs 8_800     |  (9800-8800)*-100|  (-100_000 → ròng -40_000 < -30_000 ⇒ TỰ NGẮT!)
   └─ mở mới +100 @ 9_800    |  cost_basis=9800 |          |            |              |
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết của bạn về thứ tự kiểm tra trong `RiskGate::check` và máy trạng thái `cost_basis` qua ba câu hỏi sau:

1. Giả sử một `RiskGate` cấu hình `max_order_value = 1_000_000` và `max_position = 500`, đang giữ `position = 450`. Chiến lược gửi lệnh `Buy 100 @ 12_000` (giá tham chiếu `12_000`). Chốt nào trong `RiskGate::check` sẽ chặn lệnh này và trả về biến thể `RejectReason` nào, dù lệnh này đồng thời vi phạm cả hạn mức vị thế (`450 + 100 = 550 > 500`)?
2. Một tài khoản bắt đầu từ `position = 0` với `max_daily_loss = 10_000`. Lần lượt khớp hai lệnh: `Buy 100 @ 9_000`, rồi `Sell 250 @ 8_800`. Hãy tính giá trị chính xác của `position`, `realized_pnl`, `cost_basis` và `is_killed()` sau lệnh thứ hai.
3. Ngay sau tình huống câu 2, người vận hành gọi `gate.operator_reset()` rồi chiến lược gửi ngay lệnh `Buy 50 @ 8_800` (trong ngưỡng fat-finger và hạn mức vị thế). Lệnh đó có lọt qua `gate.check(...)` hay không? Vì sao?

- **Phân tích**:
  1. Giá trị lệnh là `100 * 12_000 = 1_200_000 > 1_000_000`. Vì **chốt 5 (`ExceedsOrderValue`) đứng trước chốt 6 (`ExceedsPosition`)**, hàm trả về ngay `Err(RejectReason::ExceedsOrderValue { value: 1_200_000, limit: 1_000_000 })` mà không bao giờ chạy xuống nhánh kiểm tra vị thế. Khi viết unit test kiểm tra trần vị thế (`exceeds_position`), ta bắt buộc phải bảo đảm dữ liệu test thoả mãn các chốt đứng trước (`max_order_value`, `fat_finger`, v.v.).
  2. Sau lệnh `Buy 100 @ 9_000`: `position = +100`, `cost_basis = 9_000.0`, `realized_pnl = 0`. Ở lệnh `Sell 250 @ 8_800`: đây là ca **đảo chiều vượt qua 0**. Phần đóng `closed = 250.min(100) = 100` chốt lỗ `(8_800 - 9_000) * 100 * (+1) = -20_000` (`realized_pnl = -20_000`). Phần dư tạo vị thế mới `position = +100 - 250 = -150` với giá vốn mới `cost_basis = 8_800.0`. Vì `-20_000 < -10_000`, `is_killed()` chuyển sang **`true`**.
  3. **Không lọt qua.** Lệnh `operator_reset()` chỉ đặt `kill_switch = false` để mở chốt 1, nhưng ở chốt 7 điều kiện `self.realized_pnl < -self.limit.max_daily_loss` (`-20_000 < -10_000`) vẫn đang đúng, nên `gate.check(...)` tiếp tục chặn và trả về `Err(RejectReason::ExceedsDailyLoss { loss: 20_000, limit: 10_000 })`. Gỡ công tắc thôi là chưa đủ nếu hạn mức lỗ ngày chưa được xử lý.

</details>

---

### 3. Tín hiệu Sổ lệnh Thời gian Thực: Imbalance, Micro-Price & Cửa sổ Thống kê $O(1)$ (`StatsWindow`)

Nếu `RiskGate` giữ cho hệ thống không bị cháy tài khoản, thì lớp **Tín hiệu (*Signals*)** chịu trách nhiệm biến dòng trạng thái sổ lệnh từ [Chương 75](./chuong_75.md) thành dự báo ngắn hạn có cơ sở định lượng. Triết lý xuyên suốt ở tầng HFT là ưu tiên các đặc trưng đơn giản, có ý nghĩa vi cấu trúc rõ ràng và tính được trong thời gian hằng số $O(1)$, thay vì nhồi mô hình hộp đen chậm chạp lên đường nóng.

#### Mất cân bằng khối lượng hai bên (`imbalance`)

Ở đỉnh sổ lệnh L1/L2, ta quan sát khối lượng chờ mua tốt nhất $Q_{\text{bid}}$ và khối lượng chờ bán tốt nhất $Q_{\text{ask}}$. Chỉ số mất cân bằng chuẩn hoá được tính bởi:

$$I = \frac{Q_{\text{bid}} - Q_{\text{ask}}}{Q_{\text{bid}} + Q_{\text{ask}}} \in [-1, 1]$$

Khi $Q_{\text{bid}} = 9.000$ và $Q_{\text{ask}} = 1.000$, $I = +0{,}80$, phản ánh áp lực mua đang áp đảo gấp 9 lần bên bán. Trường hợp biên sổ rỗng ($Q_{\text{bid}} + Q_{\text{ask}} = 0$) được bảo vệ bằng trả về trực tiếp `0.0` (trung tính) để không chia cho `0`.

#### Vi giá (`micro_price`): Vì sao trọng số lại ngược?

Giá giữa (*mid-price*) $P_{\text{mid}} = \frac{P_{\text{bid}} + P_{\text{ask}}}{2}$ thường là ước lượng ngây thơ vì nó giả định xác suất giá dịch lên hay dịch xuống là `50–50`, bỏ qua hoàn toàn độ dày thanh khoản hai bên. Công thức **vi giá (*micro-price*)** sửa điểm mù này bằng cách **nhân giá một bên với khối lượng của bên đối ứng**:

$$P_{\text{micro}} = \frac{P_{\text{bid}} \cdot Q_{\text{ask}} + P_{\text{ask}} \cdot Q_{\text{bid}}}{Q_{\text{bid}} + Q_{\text{ask}}}$$

Trực giác kinh tế đằng sau trọng số nghịch đảo rất rõ ràng: giả sử giá mua tốt nhất là `8.400` với `9.000` cổ phiếu xếp hàng chờ mua, còn giá bán tốt nhất là `8.410` chỉ còn `1.000` cổ phiếu chờ bán. Hàng dài `9.000` người mua chưa được thoả mãn đang tạo lực đẩy rất mạnh lên phía giá bán mỏng manh; chỉ cần một lượng lệnh thị trường nhỏ cũng đủ quét sạch `1.000` cổ phiếu bên bán và đẩy giá giữa nhảy lên trên. Do đó, giá trị hợp lý tức thời của tài sản phải nằm gần **`P_ask` (`8.409,0`)** chứ không phải ở giữa (`8.405,0`).

Về thiết kế API Rust: khác với `imbalance` có giá trị trung tính `0.0`, một sổ lệnh hoàn toàn trống ($Q_{\text{bid}} + Q_{\text{ask}} = 0$) **không tồn tại bất kỳ ước lượng giá nào**. Trả về `0.0` sẽ tạo ra giá trị canh gác nguy hiểm khiến chiến lược tưởng giá thị trường vừa rơi xuống 0 tick! Do đó `micro_price` trả về **`Option<f64>`** (`None` khi `total == 0`), ép mọi người gọi phải xử lý trường hợp sổ rỗng ngay lúc biên dịch.

#### Cửa sổ trượt thống kê $O(1)$ (`StatsWindow`) & Bẫy dấu phẩy động

Nhiều tín hiệu thống kê (như độ lệch chuẩn chênh lệch giá cặp) cần tính trung bình $\mu$ và độ lệch chuẩn $\sigma$ trên $N$ quan sát gần nhất. Nếu mỗi lần nhận dữ liệu mới ta giữ nguyên mảng rồi lặp lại qua cả $N$ phần tử, độ phức tạp là $O(N)$ cho mỗi tick. Cấu trúc `StatsWindow` duy trì bộ nhớ đệm vòng `values: VecDeque<f64>` có dung lượng cố định `capacity`, kèm đúng hai biến tích luỹ `total: f64` và `sum_of_squares: f64`:

- Khi đẩy phần tử mới `x` vào một cửa sổ đã đầy (`self.values.len() == self.capacity`): lấy `oldest = self.values.pop_front()`, trừ `oldest` khỏi `total` và trừ `oldest * oldest` khỏi `sum_of_squares`, rồi đẩy `x` vào cuối và cộng `x`, `x * x`. Mỗi lần cập nhật chạy trong **đúng $O(1)$ phép tính** với `0` phép cấp phát thêm sau lần đầy đầu tiên (nhờ `VecDeque::with_capacity(capacity)`).
- Phương sai mẫu không chệch (hiệu chỉnh Bessel chia cho $n - 1$, trả `0.0` nếu $n < 2$):

$$s^2 = \frac{\sum_{i=1}^{n} x_i^2 - \frac{1}{n}\left(\sum_{i=1}^{n} x_i\right)^2}{n - 1}$$

Chính ở đây ẩn giấu **cạm bẫy triệt tiêu thảm khốc (*Catastrophic Cancellation*)** của số dấu phẩy động IEEE-754 `f64` (53 bit phần định trị): nếu một chuỗi giá giữ phẳng hoàn toàn ở giá trị lớn, chẳng hạn `50` mẫu bằng đúng `1_000_000.0`, cả `sum_of_squares` ($\approx 5 \times 10^{13}$) lẫn `total * total / n` đều rất lớn và gần bằng nhau. Sai số làm tròn ở bit cuối có thể khiến hiệu số `sum_of_squares - total * total / n` cho ra một số âm nhỏ như `-1e-6`. Nếu gọi `.sqrt()` trực tiếp trên số âm đó, Rust trả về **`NaN`**, làm hỏng toàn bộ nhánh so sánh `z > threshold` phía sau (mọi phép so sánh với `NaN` đều trả `false`!). Lời giải trong `StatsWindow::variance()` là **`var.max(0.0)`**, kết hợp với ngưỡng bảo vệ **`if s < 1e-9 { None }`** trong `z_score(&self, x)` để từ chối chia cho độ lệch chuẩn gần `0` khi dữ liệu không biến động. (Lưu ý kỹ thuật nâng cao: khi chạy trên chuỗi dài hàng nghìn điểm có giá trị nền rất lớn so với biên độ biến động, có thể dùng thuật toán dịch gốc hoặc thuật toán Welford kết hợp cửa sổ trượt để triệt tiêu sai số cộng dồn lâu dài).

---

### 4. Arbitrage Thống kê theo Cặp (`PairArb`): Máy Trạng thái Z-Score, Chống Tự Che & Ngưỡng Dừng

Arbitrage thống kê theo cặp (*Statistical Pairs Trading*) khai thác một hiện tượng kinh tế phổ biến: hai tài sản cùng chịu tác động của một nhân tố chung (như hai ngân hàng lớn, hai hợp đồng tương lai kỳ hạn gần nhau, hoặc cổ phiếu và chứng chỉ quỹ ETF tương ứng) có xu hướng biến động đồng hành theo tỉ lệ phòng hộ $\beta$ (*hedge ratio*):

$$S_t = P_{A,t} - \beta P_{B,t}$$

Khi cặp tài sản còn **đồng liên kết (*cointegrated*)** ([Chương 84](./chuong_84.md)), chênh lệch $S_t$ dao động ổn định quanh một giá trị trung bình ngắn hạn. Hệ thống `PairArb` chuẩn hoá độ lệch hiện tại so với cửa sổ lịch sử thành điểm chuẩn $z$:

$$z_t = \frac{S_t - \mu_{t-1}}{\sigma_{t-1}}$$

Nhìn vào cấu trúc `PairArb::update(&mut self, price_a: Price, price_b: Price) -> PairSignal`, ta thấy **bốn bất biến bắt buộc** bảo vệ chiến lược khỏi bốn lỗi kinh điển:

1. **Tính `z_score` TRƯỚC khi gọi `window.push(spread)`**: Đây là chi tiết nhỏ nhưng quyết định tính đúng đắn của toàn bộ bộ phát hiện dị thường. Nếu bạn đẩy `spread` mới vào `window` trước rồi mới tính `z_score(spread)`, thì chính cú nhảy đột biến mà bạn đang muốn phát hiện sẽ lập tức kéo `mean` về phía nó và làm phình `stddev` lên — **làm giảm giá trị `|z|` và tự che giấu tín hiệu của chính mình**! Trên cửa sổ ngắn ($N = 10$ hay $20$), lỗi thứ tự này đủ sức khiến điểm $z$ tụt xuống dưới `entry_threshold` và bỏ lỡ cơ hội vào lệnh đẹp nhất.
2. **Giữ im lặng tuyệt đối trong giai đoạn khởi động (`window_was_full`)**: Khi cửa sổ mới nhận `2` hoặc `5` điểm đầu tiên trên tổng sức chứa `100`, trung bình và phương sai mẫu cực kỳ nhiễu và bất ổn. Cờ `window_was_full = self.window.is_full()` (kiểm tra *trước* khi `push`) ép `PairArb` luôn trả `PairSignal::Hold` cho tới khi cửa sổ chứa đủ `capacity` quan sát lịch sử.
3. **Không bao giờ mở chồng vị thế (`open_signal: Option<PairSignal>`)**: `PairArb` vận hành như một máy trạng thái hai pha rõ rệt:
   - Khi đang **phẳng (`None`)**: Nếu `z > entry_threshold`, tài sản $A$ đang đắt bất thường so với $B$, mở cặp vị thế bán $A$ – mua $B$ (`PairSignal::OpenLongB`, lưu `open_signal = Some(PairSignal::OpenLongB)`). Ngược lại nếu `z < -entry_threshold`, $A$ đang rẻ bất thường so với $B$, mở cặp mua $A$ – bán $B$ (`PairSignal::OpenLongA`).
   - Khi đang **có vị thế mở (`Some(_)`)**: Nhánh `None` không bao giờ chạy lại — chiến lược chỉ có thể giữ nguyên (`Hold`) hoặc đóng sạch (`Close`), ngăn hoàn toàn tình trạng liên tục bồi thêm vị thế mới vào cùng một kèo.
4. **Ngưỡng cắt lỗ gãy quan hệ (`stop_threshold`) đứng cạnh ngưỡng chốt lời (`exit_threshold`)**: Khi đang giữ vị thế, điều kiện thoát là `z.abs() > self.stop_threshold || z.abs() < self.exit_threshold`. Nếu chênh lệch hồi quy về vùng cân bằng ($\lvert z \rvert < 0{,}5\sigma$), ta chốt lời bình thường. Ngược lại, nếu chênh lệch không co lại mà tiếp tục xé toạc vượt quá `4.0σ`, đó **không phải "cơ hội còn ngon hơn"** như trực giác đánh gấp thếp (*martingale*) thường lầm tưởng — mà là tín hiệu cảnh báo **quan hệ đồng liên kết giữa $A$ và $B$ đã bị phá vỡ về mặt cấu trúc**. Đóng vị thế ngay lập tức tại $4\sigma$ để bảo toàn vốn là nguyên tắc sống còn.

```text
BỘ NHỚ `StatsWindow` & MÁY TRẠNG THÁI `PairArb` (`ch77`)
──────────────────────────────────────────────────────────────────────────────────────────

  [1] BỐ CỤC BỘ NHỚ `StatsWindow` (O(1) per push):
      STACK                                        HEAP (`VecDeque<f64>`, cap = W)
      ┌──────────────────────────────┐             ┌─────┬─────┬─────┬─────┬──────┐
      │ values: VecDeque (ptr,cap..) │────────────►│ s_0 │ s_1 │ ... │     │s_W-1 │
      │ capacity: usize              │             └─────┴─────┴─────┴─────┴──────┘
      │ total: f64  (∑ x)            │               ▲ pop_front           ▲ push_back
      │ sum_of_squares: f64 (∑ x²)   │               │ (trừ khỏi tổng)     │ (cộng vào tổng)
      └──────────────────────────────┘
      * Thứ tự vàng trong `PairArb::update`:
        (a) warm = window.is_full()  (b) z = window.z_score(spread)  (c) window.push(spread)

  [2] MÁY TRẠNG THÁI `PairArb` THEO TRỤC Z-SCORE:
      -∞ ◄────── [ -stop (-4σ) ] ◄─── [ -entry (-2σ) ] ── [ -exit (-0.5σ) .. +exit (+0.5σ) ] ───► [ +entry (+2σ) ] ───► [ +stop (+4σ) ] ──► +∞
                      │                     │                         │                                │                    │
      Từ trạng thái   │                     ▼                         │                                ▼                    │
      `None` (Phẳng): │             `OpenLongA` (Mua A, Bán B)        │                        `OpenLongB` (Bán A, Mua B)   │
                      ▼                                               ▼                                                     ▼
      Từ `Some(_)`:  CẮT LỖ (`Close`)                        CHỐT LỜI (`Close`)                                    CẮT LỖ (`Close`)
                     (Quan hệ gãy!)                          (Hồi quy thành công!)                                 (Quan hệ gãy!)
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm tra ba bẫy logic khi vận hành tín hiệu sổ lệnh và chiến lược cặp:

1. Tại đỉnh sổ lệnh một mã chứng khoán có mức mua `8_400` × `100` cổ phiếu và mức bán `8_410` × `900` cổ phiếu. Không cần chạy máy, hãy tính `imbalance` và `micro_price`, và giải thích vì sao `micro_price` lại **thấp hơn** giá giữa `8_405`?
2. Nếu một kỹ sư sửa `StatsWindow::variance()` bằng cách bỏ `.max(0.0)` để "tiết kiệm một phép so sánh", lỗi gì có thể bùng phát trong `PairArb` khi chuỗi chênh lệch $S_t$ duy trì hằng số ở mức giá lớn (ví dụ `1_000_000.0`) trong suốt `50` nhịp liên tiếp?
3. Trong `PairArb::update`, giả sử ta đổi thứ tự hai dòng thành: gọi `self.window.push(spread)` **trước**, rồi mới gọi `self.window.z_score(spread)`. Trên một cửa sổ ngắn `capacity = 10` vốn đang ổn định quanh `0 ± 1`, khi có cú nhảy bất ngờ `spread = +10`, chuyện gì xảy ra với điểm `z` tính được và quyết định vào lệnh?

- **Phân tích**:
  1. `imbalance = (100 - 900) / (100 + 900) = -800 / 1000 = -0.80` (áp lực bán áp đảo). Theo công thức trọng số nghịch đảo: $P_{\text{micro}} = \frac{8400 \cdot 900 + 8410 \cdot 100}{1000} = 8401{,}0$ tick. Con số này thấp hơn giá giữa `8_405` và nằm sát mức mua `8_400` vì bên bán đang chất `900` đơn vị đè xuống trong khi bên mua chỉ chống đỡ bằng `100` đơn vị — áp lực bán chưa khớp sẽ kéo giá thị trường đi xuống.
  2. Khi toàn bộ `50` phần tử bằng `1_000_000.0`, phép tính `(sum_of_squares - total * total / n)` bị ảnh hưởng bởi làm tròn dấu phẩy động 64-bit và có thể trả về một số âm nhỏ như `-1e-7`. Khi không có `.max(0.0)`, `variance().sqrt()` trả về **`NaN`**. Trong `z_score`, phép so sánh `if s < 1e-9` với `NaN` đánh giá ra `false` (vì mọi phép so sánh thứ tự với `NaN` đều là `false`!), nên `z_score` trả về `Some(NaN)` thay vì `None` — đưa thẳng `NaN` vào máy trạng thái `PairArb`!
  3. Nếu `push` trước khi tính `z_score`, cú nhảy `+10` tự nó bị cộng vào trung bình mới (kéo `mean` tăng lên `+1`) và làm phình mạnh `sum_of_squares` (đẩy `stddev` tăng vọt lên khoảng `3,1` thay vì giữ ở mức nền `~0,8`). Kết quả là điểm `z` tính ra bị thu nhỏ chỉ còn khoảng `(10 - 1) / 3.1 ≈ 2.9` thay vì `~12.5` (hoặc tụt hẳn dưới ngưỡng `entry_threshold` nếu biên độ vừa phải) — điểm dị biến tự làm loãng và che giấu chính mình.

</details>

---

### 5. Định cỡ Vị thế & Thước đo Rủi ro: Kelly Phân đoạn, Biến động Mục tiêu, Drawdown & Sharpe

Có tín hiệu tốt và cổng rủi ro an toàn vẫn chưa đủ để sống sót dài hạn: câu hỏi thứ ba quyết định sự tồn vong của một bàn giao dịch là **nên đặt cược bao nhiêu vốn cho mỗi cơ hội?**

#### Công thức Kelly (`kelly_fraction`) & Vì sao Kelly toàn phần là bẫy thực chiến

Năm 1956, nhà toán học John Kelly Jr. tại Bell Labs chứng minh tỉ lệ vốn $f^*$ tối ưu hoá tốc độ tăng trưởng luỹ tiến kỳ vọng của tài sản trong dài hạn (tương đương tối đa hoá kỳ vọng của $\ln(\text{vốn})$):

$$f^* = \frac{p \cdot b - q}{b}, \qquad q = 1 - p$$

Trong đó $p$ là xác suất thắng, $q = 1 - p$ là xác suất thua, và $b$ là tỉ lệ tiền ăn được khi thắng chia cho tiền mất khi thua (*win/loss ratio*). Ví dụ: thắng `55%` ($p = 0{,}55$), ăn 1 thua 1 ($b = 1{,}0$) $\implies f^* = \frac{0{,}55 \cdot 1 - 0{,}45}{1} = 0{,}10$ (`10%` vốn). Nếu lợi thế bằng `0` hoặc âm (chẳng hạn thắng `45%` ăn 1 thua 1 $\implies p \cdot b - q = -0{,}10$), hàm `kelly_fraction` dùng `.max(0.0)` để trả về **`0.0`** — công thức tự bảo bạn không được đặt cược khi không có lợi thế.

Thế nhưng, gần như **không một quỹ định lượng thực chiến nào chạy ở mức `1.0 × Kelly`**, mà thường dùng **`1/4` đến `1/2` Kelly** (`fractional_kelly(p, b, 0.25)`), vì hai lý do toán học khốc liệt:

1. **Đường cong tăng trưởng bất đối xứng trừng phạt tàn bạo lỗi cược quá mức (*Overbetting Penalty*)**:
   Xét hàm tăng trưởng logarit theo phiên $g(f) = p \ln(1 + b f) + q \ln(1 - f)$. Quanh đỉnh tối ưu $f^*$, đường cong có dạng parabol úp ngược:
   - Nếu bạn cược **một nửa Kelly ($0{,}5 f^*$)**, tốc độ tăng trưởng dài hạn vẫn đạt khoảng **$75\%$ tốc độ tối đa**, trong khi phương sai (độ xóc của đường vốn) giảm tới **$75\%$** (còn $0{,}5^2 = 1/4$)! Dùng **$1/4$ Kelly** vẫn giữ được **$43{,}75\%$** tốc độ tăng trưởng cực đại nhưng cắt giảm biến động tới **$93{,}75\%$**!
   - Ngược lại, nếu bạn **ước lượng nhầm $p$ cao hơn sự thật chỉ một chút** — ví dụ xác suất thắng thật là $55\%$ ($f^*_{\text{thật}} = 10\%$, $b = 1$) nhưng dữ liệu thử nghiệm khiến bạn tưởng $p = 60\%$ ($f^*_{\text{ước lượng}} = 20\% = 2 f^*_{\text{thật}}$) — bạn đang cược gấp đôi mức tối ưu. Tại đúng điểm $2 f^*$, tốc độ tăng trưởng dài hạn **rơi thẳng về `0`**; chỉ cần lệch thêm $1\%$ nữa (tưởng $p = 61\%$), tài khoản **chắc chắn tiến về phá sản theo thời gian dù từng ván vẫn có kỳ vọng dương**!
2. **Dao động sụt giảm khổng lồ ở Kelly toàn phần**: Ngay cả khi bạn biết chính xác tuyệt đối $p$ và $b$, ở mức Kelly toàn phần, xác suất để tài sản bị sụt giảm một nửa ($50\%$) từ đỉnh tại một thời điểm bất kỳ trong quá trình giao dịch vẫn là khoảng $50\%$! Rất ít nhà đầu tư hay ban quản trị rủi ro chịu đựng được cú sụt $50\%$ mà không rút vốn giữa chừng.

#### Định cỡ theo mục tiêu biến động (`size_by_volatility`)

Trong thực tế quản lý danh mục nhiều tài sản, một cổ phiếu công nghệ biến động $40\%$/năm mang rủi ro khác hẳn một trái phiếu hoặc cổ phiếu phòng thủ biến động $10\%$/năm. Nếu đặt cùng một số tiền `1.000.000` vào cả hai mã, danh mục thực chất bị chi phối hoàn toàn bởi mã biến động mạnh. Công thức cân bằng biến động giải quyết vấn đề này:

$$w = \min\left(\frac{\sigma_{\text{mục tiêu}}}{\sigma_{\text{tài sản}}},\; 1{,}0\right), \qquad Q = \left\lfloor \frac{\text{capital} \cdot w}{\text{price}} \right\rfloor$$

Khi biến động tài sản gấp `4` lần biến động mục tiêu ($\sigma_{\text{tài sản}} = 0{,}40$, $\sigma_{\text{mục tiêu}} = 0{,}10$), tỉ trọng $w$ tự động co lại còn $0{,}25$ (`2.500` đơn vị thay vì `10.000` đơn vị tại giá `100`), giữ đóng góp rủi ro bằng tiền của hai mã ngang bằng nhau. Đặc biệt chú ý chốt chặn **`.min(1.0)`**: nếu một tài sản có độ biến động rất thấp (`0.05` so với mục tiêu `0.40`), tỉ số thô sẽ lên tới `8,0` (tức tự động vay ký quỹ đòn bẩy `8×`!). Chặn trên ở `1.0` bảo đảm chiến lược **không bao giờ tự ý dùng đòn bẩy ngầm** vượt quá số vốn cấp phát, đồng thời kiểm tra `asset_vol <= 0.0 || price <= 0` trả về `0` an toàn.

#### Thước đo rủi ro đường vốn (`RiskMetrics` & `measure_risk`)

Để đánh giá công bằng một chiến lược sau khi chạy mô phỏng hoặc phát lại phiên ([Chương 76](./chuong_76.md)), không thể chỉ nhìn vào tổng lãi `total_pnl`. Hàm `measure_risk(equity_curve: &[i64])` quét đường vốn trong một lượt $O(N)$ để trích xuất đầy đủ:

- **Sụt giảm tối đa tuyệt đối (`max_drawdown`)** và **tỉ lệ sụt giảm (`ratio_drawdown`)**: Tại mỗi điểm `v` của đường vốn, cập nhật đỉnh trượt `peak = peak.max(v)` rồi đo khoảng rơi từ đỉnh đó `peak - v`. Phải cực kỳ chú ý một **lỗi kinh điển đã từng xảy ra khi phát triển chương này**: tính `ratio_drawdown = max_drawdown / global_max_peak` (chia cho đỉnh cao nhất cả chuỗi sau khi kết thúc vòng lặp) thay vì chia cho **đỉnh ngay trước cú sụt**! Xét chuỗi `[100, 50, 1_000]`: ở thời điểm giữa, tài khoản bị bốc hơi đúng một nửa từ `100` xuống `50` (**`-50%`**), sau đó mới tăng lên `1.000`. Nếu chia cho đỉnh cuối cùng `1.000`, công thức sai sẽ báo cáo sụt giảm chỉ `50 / 1000 = 5%` — che giấu hoàn toàn thảm hoạ từng xảy ra! Cập nhật `ratio_dd = ratio_dd.max((peak - v) as f64 / peak as f64)` ngay trong vòng lặp (khi `peak > 0`) ghi nhận chính xác `0.50` (`50%`).
- **Tỉ số Sharpe theo phiên (`sharpe_ratio`)**: Trên chuỗi thay đổi từng bước `deltas = windows(2)`, tính `mean / sd` (ở phiên bản đơn giản này tính theo phiên, chưa trừ lãi suất phi rủi ro và chưa nhân hệ số quy năm $\sqrt{252}$). Hai giới hạn toán học cần ghi nhớ:
  1. Nếu đường vốn tăng thẳng tắp tuyệt đối (ví dụ `+500` đều tăm tắp mọi phiên), độ lệch chuẩn bằng `0`, nên hàm bảo vệ bằng `if sd < 1e-12 { 0.0 }` để tránh chia cho `0`. Đây chính là lý do đường vốn `"êm"` trong bài kiểm thử `a_smooth_curve_has_a_higher_sharpe` của crate `ch77` phải cộng thêm nhiễu nhỏ `(i % 5) * 40` — đường vốn không nhiễu không tồn tại ngoài đời thực.
  2. Tỉ số Sharpe trừng phạt biến động **tăng** mạnh giống hệt biến động **giảm** mạnh (đó là lý do trong quản trị quỹ hiện đại người ta thường dùng thêm Sortino ratio chỉ phạt độ lệch âm, và luôn đọc cặp `sharpe_ratio` cùng `max_drawdown` / `ratio_drawdown`).

Thực nghiệm trong `code/ch77/src/main.rs` đối chiếu trực tiếp hai đường vốn chạy qua `100` phiên từ cùng mốc xuất phát `100_000`:
- Đường **`êm`** (`smooth`): tổng lãi **`49.660`**, sụt giảm sâu nhất **`0`**, thắng `99/99` phiên, tỉ số Sharpe **`6,34`**.
- Đường **`xóc`** (`choppy`): tổng lãi **`115.500`** (gấp hơn đôi đường êm!), nhưng phải gánh cú sụt sâu nhất **`8.000`** giữa đường, chỉ thắng `66/99` phiên, tỉ số Sharpe rớt xuống **`0,18`** (thấp hơn đường êm khoảng **`35` lần**!).

Con số đó giải thích vì sao sụt giảm quan trọng hơn lợi nhuận danh nghĩa: một đường vốn lãi gấp đôi nhưng liên tục sụt sâu khiến nhà đầu tư rút vốn và ban quản trị cắt hạn mức đúng ngay đáy, biến lợi nhuận trên giấy thành khoản lỗ thực tế.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng trực giác định lượng về công thức Kelly, cân bằng biến động và thước đo rủi ro:

1. Một chiến lược có xác suất thắng thật là $p = 0{,}55$ và tỉ lệ ăn/thua $b = 1{,}0$. Nếu nhóm nghiên cứu do quá khớp (*overfitting*) trên dữ liệu cũ ước lượng nhầm $p = 0{,}60$, giá trị `kelly_fraction(0.60, 1.0)` bằng bao nhiêu, và tỉ lệ tăng trưởng dài hạn khi cược ở mức đó so với mức tối ưu thật sẽ ra sao? Nếu ngược lại họ áp dụng `fractional_kelly(0.60, 1.0, 0.25)`, mức cược thực tế là bao nhiêu phần trăm vốn?
2. Cho đường vốn theo các phiên là `[1_000, 1_200, 600, 3_000]`. Hàm `measure_risk` sẽ trả về `max_drawdown` và `ratio_drawdown` bằng bao nhiêu? Nếu một đoạn mã sai tính `ratio_drawdown` bằng `max_drawdown / peak_cuối`, sai số che khuất sẽ là bao nhiêu phần trăm?
3. Giả sử bạn dùng `size_by_volatility(1_000_000, 0.20, 0.05, 1_000)`. Nếu quên phép chặn `.min(1.0)`, hàm sẽ mua bao nhiêu đơn vị cổ phiếu và tổng giá trị lệnh chiếm bao nhiêu lần vốn gốc `1_000_000`?

- **Phân tích**:
  1. Với ước lượng sai $p = 0{,}60$, `kelly_fraction(0.60, 1.0) = (0.60 * 1.0 - 0.40) / 1.0 = 0.20` (`20%` vốn), trong khi Kelly tối ưu thật cho $p = 0{,}55$ chỉ là `10%` (`0.10`). Cược `20% = 2 f*` đẩy tốc độ tăng trưởng logarit dài hạn rơi về xấp xỉ **`0`** (tính chính xác: $0{,}55 \ln(1{,}2) + 0{,}45 \ln(0{,}8) \approx 0{,}10028 - 0{,}10041 = -0{,}00013 < 0$, thực tế đã âm nhẹ!). Ngược lại, dùng `fractional_kelly(0.60, 1.0, 0.25)` chỉ đặt **`5%`** vốn (`0.05`), nằm an toàn ở vùng nửa trái an toàn dưới $f^*_{\text{thật}} = 10\%$ và vẫn giữ tăng trưởng dương vững chắc.
  2. Trong `measure_risk`, khi quét tới `1_200` thì `peak = 1_200`; tới `600`, cú sụt là `1_200 - 600 = 600` $\implies$ `max_drawdown = 600` và `ratio_drawdown = 600.0 / 1_200.0 = 0.50` (**`50%`**). Tới `3_000`, `peak` nâng lên `3_000` nhưng không có cú sụt mới, nên `ratio_drawdown` giữ nguyên **`0.50`**. Nếu chia cho `peak_cuối = 3_000`, kết quả sai tụt xuống còn `600 / 3_000 = 0.20` (`20%`) — che mất hơn một nửa mức độ rủi ro thực tế (`30` điểm phần trăm)!
  3. Không có `.min(1.0)`, trọng số $w = 0{,}20 / 0{,}05 = 4{,}0$. Với giá `1_000`, hàm sẽ mua `4_000` cổ phiếu tương ứng tổng giá trị lệnh `4_000_000` — âm thầm tạo đòn bẩy **`4×`** toàn bộ vốn `1_000_000`! Nhờ `.min(1.0)`, `size_by_volatility` khoá chặt tại `1_000` cổ phiếu (`100%` vốn).

</details>

---

### 6. Bảng Đối Chiếu Liên Ngôn Ngữ (`C / C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Khi triển khai cùng một bộ ba — **cổng rủi ro trước lệnh (`RiskGate`)**, **cửa sổ thống kê & chiến lược cặp (`StatsWindow`, `PairArb`)**, và **định cỡ & đo rủi ro (`kelly_fraction`, `measure_risk`)** — trên bốn hệ sinh thái ngôn ngữ công nghiệp phổ biến, sự khác biệt về an toàn kiểu dữ liệu, kiểm soát độ trễ đuôi và khả năng chứng minh bất biến thể hiện rất rõ rệt:

| Tiêu chí kỹ thuật | `C / C++` (C++20 / Đường nóng truyền thống) | `Python` (CPython / NumPy / Nghiên cứu) | `Go` (Dịch vụ điều phối & Gateway) | `Rust 2024` (`ch77` — Thuần `std`) |
|---|---|---|---|---|
| **Biểu diễn giá, vị thế & tràn số** | Thường dùng `int64_t`; nhưng trộn `uint64_t` và `int64_t` tự động ép kiểu ngầm sang không dấu (*usual arithmetic conversions*) gây lỗi tràn vị thế cực khó dò. | Số nguyên độ dài tuỳ ý không tràn, nhưng trộn `int`/`float` tự động chuyển kiểu và làm mất độ chính xác tick khi ghép với `float` 64-bit. | Cấm ép kiểu ngầm nhưng tràn số nguyên im lặng hoàn toàn lúc chạy ở cả debug lẫn production (`uint64` trừ âm quay vòng). | Ép kiểu tường minh `as f64`, phân tách rạch ròi `i64` cho vị thế có dấu; chế độ debug bắt tràn số học ngay, giúp phát hiện sớm khi kiểm thử. |
| **Cấu trúc lỗi & tính vét cạn cổng rủi ro** | Trả mã lỗi số nguyên `int` hoặc `enum` không mang dữ liệu đi kèm (`FatFinger` không gắn sẵn `deviation_pct`); `switch` dễ bỏ sót nhánh nếu thiếu cờ cảnh báo nghiêm ngặt. | Ném ngoại lệ (`raise RiskRejected`) tốn chi phí mở rộng khung ngăn xếp (*stack unwinding*) hàng microsecond ngay trên đường nóng xử lý lệnh. | Trả cặp `(bool, error)` hoặc interface lỗi; thiếu kiểu tổng đại số (*sum type*) để ép người gọi xử lý hết mọi lý do từ chối cụ thể. | `Result<(), RejectReason>` là kiểu tổng mang dữ liệu chi tiết không cấp phát heap (ngoại trừ cấu trúc nhẹ trên stack), `match` vét cạn ép xử lý đủ mọi lý do chặn. |
| **Khoảng trống dữ liệu & `NaN`** | Phải tự quy ước giá trị canh gác (`-1.0` hay `NAN`) cho `micro_price` khi sổ rỗng hoặc `z_score` khi `stddev == 0`; quên kiểm tra là tính sai âm thầm. | `np.nan` hoặc `None` kiểm tra ở runtime; một phép chia cho `0` trong NumPy thường chỉ phát cảnh báo rồi thả `nan` trôi dọc cả đường ống tín hiệu. | Trả `(float64, bool)` hoặc `(float64, error)`; không ngăn được lập trình viên vô tình đọc biến `float64` khi quên kiểm tra `ok`. | Trả **`Option<f64>`**: hệ thống kiểu ngăn tuyệt đối việc cộng trừ trực tiếp giá trị rỗng; buộc mở gói an toàn trước khi dùng. |
| **Độ trễ đuôi trên đường nóng & `VecDeque`** | `std::deque` cấp phát theo khối bộ nhớ rời rạc gây trượt cache; thường phải viết vòng đệm tĩnh thủ công dễ mắc lỗi con trỏ. | `collections.deque` đóng gói từng đối tượng `float` trên heap, chịu ảnh hưởng GIL và trình thu gom rác (*GC*). | Slice dùng như hàng đợi dễ rò rỉ bộ nhớ mảng nền (*backing array leak*) nếu không cắt đặt lại; GC có thể gây gai trễ đúng lúc bão lệnh. | `VecDeque` là bộ đệm vòng liền kề bộ nhớ (*contiguous ring buffer*), tái sử dụng bộ nhớ trong $O(1)$ không GC, giữ độ trễ đuôi phẳng lặng. |
| **Tính di động & Tích hợp đa mục tiêu** | Phụ thuộc chuẩn ABI và thư viện OS khi chuyển sang mô phỏng web hay hộp cát cô lập. | Không thể nhúng trực tiếp vào đường nóng nano-giây hay phần cứng hạn chế tài nguyên. | Nhị phân tĩnh kèm runtime Go và GC nặng vài MB, khó nhúng vào vùng nhớ hạn chế hoặc `wasm32` tối giản. | `ch77` viết thuần `std` không phụ thuộc ngoài, biên dịch đồng nhất cho máy chủ Linux/macOS/Windows lẫn `wasm32-wasip1` mà giữ nguyên tính tất định từng bit. |

#### Chuẩn mực `Effective Rust`: Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Cho phép "cửa hậu" bỏ qua cổng rủi ro hoặc dùng `u64` cho vị thế ròng**:
   - ❌ **Đối mẫu**: Thêm trường `pub bypass_risk: bool` vào `RiskGate` để "chạy benchmark cho nhanh", hoặc khai báo `position: u64` rồi trừ khối lượng bán bằng `self.position - qty`.
   - ✅ **Chuẩn mực**: Giữ `RiskGate::check` là cửa ải bắt buộc duy nhất không có nhánh bỏ qua; dùng `i64` cho `position` và `Side::sign()`, giúp biểu diễn tự nhiên cả vị thế mua ròng, bán khống và đảo chiều mà không tràn âm.
2. **Đếm dòng tiền thay cho giá vốn trung bình & bỏ sót ca đảo chiều**:
   - ❌ **Đối mẫu**: Cộng thẳng `price * quantity` vào `realized_pnl` khi bán, hoặc dùng chung một nhánh đóng lệnh cho trường hợp bán vượt quá vị thế đang nắm giữ.
   - ✅ **Chuẩn mực**: Duy trì `cost_basis: f64` trong `RiskGate`, tách tường minh ba pha của `record_fill`: bình quân có trọng số khi mở thêm, chốt lãi lỗ phần `closed = quantity.min(prev.abs())` khi giảm vị thế, đặt `cost_basis = 0.0` khi phẳng về `0`, và khởi tạo lại `cost_basis = price as f64` cho phần dư khi đảo chiều.
3. **Sắp sai thứ tự kiểm tra, đặt `operator_reset` bỏ qua trần lỗ, hoặc tính `z_score` sau khi `push`**:
   - ❌ **Đối mẫu**: Đặt kiểm tra `ExceedsOrderValue` trước hoặc lẫn lộn không nhất quán, cho `operator_reset()` xoá luôn trạng thái chặn dù `realized_pnl` vẫn vượt `-max_daily_loss`, hoặc đẩy `spread` mới vào `StatsWindow` trước khi tính `z_score(spread)`.
   - ✅ **Chuẩn mực**: Xếp các chốt từ rẻ & nghiêm trọng nhất (`kill_switch`) tới đắt nhất (`VecDeque` rate limit); giữ `ExceedsDailyLoss` độc lập với `kill_switch` để người vận hành phải giải quyết căn nguyên lỗ; luôn gọi `z_score(spread)` **trước** `window.push(spread)` để điểm dị biến không tự che mình.
4. **Dùng `.unwrap()` trên hàm thống kê hoặc quên chống `NaN` ở phép tính phương sai**:
   - ❌ **Đối mẫu**: Viết `(sum_sq - total * total / n) / (n - 1.0)` rồi lấy `.sqrt()` trực tiếp không qua `.max(0.0)`, và gọi `micro_price(...).unwrap()` hay `z_score(...).unwrap()` ở đường nóng chiến lược.
   - ✅ **Chuẩn mực**: Kẹp phương sai bằng `.max(0.0)` chống sai số triệt tiêu IEEE-754, trả `Option<f64>` khi mẫu số bằng `0` hoặc `stddev < 1e-9`, và mở gói tường minh bằng `let Some(...) = ... else { return PairSignal::Hold; }` để luồng chạy an toàn trước mọi dữ liệu phẳng hoặc sổ rỗng.
5. **Cược Kelly toàn phần và chia tỉ lệ sụt giảm cho đỉnh cuối chuỗi**:
   - ❌ **Đối mẫu**: Đưa thẳng `kelly_fraction(p, b)` vào cấp vốn thật bất chấp sai số ước lượng `p`, không chặn `weight` trong `size_by_volatility`, và tính `ratio_drawdown = max_drawdown / global_peak` sau khi kết thúc vòng lặp.
   - ✅ **Chuẩn mực**: Dùng `fractional_kelly(..., 0.25..0.5)`, chặn tỉ trọng biến động bằng `.min(1.0)` để cấm đòn bẩy ngầm, và cập nhật `ratio_dd` ngay tại từng bước bằng đỉnh trượt `peak` ngay trước cú sụt.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ toàn bộ hơn `1.290` dòng mã nguồn thô thành một khối khổng lồ khó theo dõi, năm thí nghiệm độc lập dưới đây bóc tách từng lớp của `ch77` thành các chương trình Rust 2024 thuần `std` ngắn gọn, biên dịch và chạy trực tiếp được để bạn kiểm chứng từng bất biến trước khi khám phá kiến trúc tổng hợp trong [code/ch77/src/main.rs](./code/ch77/src/main.rs).

### Thí nghiệm 1: Cổng rủi ro trước lệnh (`RiskGate`) — Thứ tự kiểm tra, Cửa sổ trượt & Công tắc ngắt

Thí nghiệm đầu tiên dựng một cổng rủi ro 8 chốt thu gọn, kiểm chứng tuần tự: lệnh hợp lệ lọt qua, ngón tay béo `84.000` so với tham chiếu `8.400` bị chặn ở chốt 4, lệnh bán khống `-500` vượt trần `400` bị chặn ở chốt 6, cửa sổ trượt `1` giây cho qua đúng `3` lệnh rồi nới lại khi sang giây tiếp theo, và sau khi `killed` được gỡ bỏ thủ công, lỗ ngày `-15.000` vẫn chặn lệnh mới tại chốt 7.

```rust
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side { Buy, Sell }
impl Side {
    fn sign(self) -> i64 { match self { Side::Buy => 1, Side::Sell => -1 } }
}

#[derive(Debug, PartialEq)]
enum Reject {
    KillSwitchOn,
    NonPositiveQty(i64),
    NonPositivePrice(i64),
    FatFinger { price: i64, reference: i64 },
    ExceedsValue { value: i64, limit: i64 },
    ExceedsPosition { after: i64, limit: i64 },
    ExceedsDailyLoss { loss: i64, limit: i64 },
    ExceedsRate { count: usize, limit: usize },
}

struct Gate {
    max_value: i64,
    max_pos: i64,
    max_loss: i64,
    max_rate: usize,
    fat_finger_pct: f64,
    position: i64,
    realized_pnl: i64,
    killed: bool,
    times: VecDeque<u64>,
}

impl Gate {
    fn check(&mut self, side: Side, price: i64, qty: i64, ref_px: i64, now_ns: u64) -> Result<(), Reject> {
        if self.killed { return Err(Reject::KillSwitchOn); }
        if qty <= 0 { return Err(Reject::NonPositiveQty(qty)); }
        if price <= 0 { return Err(Reject::NonPositivePrice(price)); }
        if ref_px > 0 && ((price - ref_px).abs() as f64 / ref_px as f64) > self.fat_finger_pct {
            return Err(Reject::FatFinger { price, reference: ref_px });
        }
        let value = price * qty;
        if value > self.max_value { return Err(Reject::ExceedsValue { value, limit: self.max_value }); }
        let after = self.position + side.sign() * qty;
        if after.abs() > self.max_pos { return Err(Reject::ExceedsPosition { after, limit: self.max_pos }); }
        if self.realized_pnl < -self.max_loss {
            return Err(Reject::ExceedsDailyLoss { loss: -self.realized_pnl, limit: self.max_loss });
        }
        while let Some(&t) = self.times.front() {
            if now_ns.saturating_sub(t) >= 1_000_000_000 { self.times.pop_front(); } else { break; }
        }
        if self.times.len() >= self.max_rate {
            return Err(Reject::ExceedsRate { count: self.times.len(), limit: self.max_rate });
        }
        self.times.push_back(now_ns);
        Ok(())
    }
}

fn main() {
    let mut g = Gate {
        max_value: 5_000_000, max_pos: 400, max_loss: 10_000, max_rate: 3,
        fat_finger_pct: 0.10, position: 0, realized_pnl: 0, killed: false, times: VecDeque::new(),
    };
    assert_eq!(g.check(Side::Buy, 8_400, 100, 8_400, 1_000_000_000), Ok(()));
    assert_eq!(g.check(Side::Buy, 84_000, 1, 8_400, 1_000_100_000), Err(Reject::FatFinger { price: 84_000, reference: 8_400 }));
    assert_eq!(g.check(Side::Sell, 8_400, 500, 8_400, 1_000_200_000), Err(Reject::ExceedsPosition { after: -500, limit: 400 }));
    assert_eq!(g.check(Side::Buy, 8_400, 10, 8_400, 1_000_300_000), Ok(()));
    assert_eq!(g.check(Side::Buy, 8_400, 10, 8_400, 1_000_400_000), Ok(()));
    assert_eq!(g.check(Side::Buy, 8_400, 10, 8_400, 1_000_500_000), Err(Reject::ExceedsRate { count: 3, limit: 3 }));
    assert_eq!(g.check(Side::Buy, 8_400, 10, 8_400, 2_000_000_000), Ok(()));

    g.realized_pnl = -15_000;
    g.killed = true;
    assert_eq!(g.check(Side::Buy, 8_400, 1, 8_400, 2_100_000_000), Err(Reject::KillSwitchOn));
    g.killed = false; // operator_reset vẫn không cho chạy nếu realized_pnl vẫn vượt trần!
    assert_eq!(g.check(Side::Buy, 8_400, 1, 8_400, 2_200_000_000), Err(Reject::ExceedsDailyLoss { loss: 15_000, limit: 10_000 }));
    println!("Thí nghiệm 1 OK: 8 tầng kiểm tra & cửa sổ trượt hoạt động chuẩn xác!");
}
```

### Thí nghiệm 2: Hạch toán Giá vốn Trung bình (`cost_basis`) qua Mở rộng, Đóng bớt & Đảo chiều

Thí nghiệm thứ hai theo dõi sổ kế toán vị thế qua một chu kỳ giao dịch đầy đủ: mở hai lô mua khác giá (`8_000` và `9_000`) tạo giá vốn trung bình `8_500.0`, bán `300` ở `8_800` để chốt lãi phần đóng `200` (`+60_000`) đồng thời **đảo chiều** sang `-100` ở giá vốn mới `8_800.0`, đóng sạch vị thế bán khống ở `8_600` (đưa `cost_basis` về `0.0`), và kích hoạt tự động `kill_switch` khi một giao dịch thua lỗ kéo `realized_pnl` xuống dưới `-max_daily_loss`.

```rust
#[derive(Clone, Copy)]
enum Side { Buy, Sell }
impl Side { fn sign(self) -> i64 { match self { Side::Buy => 1, Side::Sell => -1 } } }

struct CostLedger {
    position: i64,
    cost_basis: f64,
    realized_pnl: i64,
    max_daily_loss: i64,
    kill_switch: bool,
}

impl CostLedger {
    fn record_fill(&mut self, side: Side, price: i64, qty: i64) {
        let prev = self.position;
        let d = side.sign() * qty;
        if prev == 0 || prev.signum() == d.signum() {
            let total = (prev.abs() + qty) as f64;
            self.cost_basis = (self.cost_basis * prev.abs() as f64 + price as f64 * qty as f64) / total;
            self.position = prev + d;
        } else {
            let closed = qty.min(prev.abs());
            self.realized_pnl += ((price as f64 - self.cost_basis) * closed as f64 * prev.signum() as f64) as i64;
            self.position = prev + d;
            if self.position == 0 {
                self.cost_basis = 0.0;
            } else if self.position.signum() != prev.signum() {
                self.cost_basis = price as f64; // Đảo chiều: phần dư mở giá vốn mới!
            }
        }
        if self.realized_pnl < -self.max_daily_loss {
            self.kill_switch = true;
        }
    }
}

fn main() {
    let mut l = CostLedger { position: 0, cost_basis: 0.0, realized_pnl: 0, max_daily_loss: 100_000, kill_switch: false };
    l.record_fill(Side::Buy, 8_000, 100);
    l.record_fill(Side::Buy, 9_000, 100);
    assert!((l.cost_basis - 8_500.0).abs() < 1e-9);
    assert_eq!(l.realized_pnl, 0);

    // Bán 300 @ 8_800: đóng 200 (+60_000) và đảo chiều sang -100 @ giá vốn mới 8_800!
    l.record_fill(Side::Sell, 8_800, 300);
    assert_eq!(l.position, -100);
    assert_eq!(l.realized_pnl, 60_000);
    assert!((l.cost_basis - 8_800.0).abs() < 1e-9);

    // Mua lại 100 @ 8_600: đóng hết vị thế bán khống (+20_000), đưa giá vốn về 0.0
    l.record_fill(Side::Buy, 8_600, 100);
    assert_eq!(l.position, 0);
    assert_eq!(l.realized_pnl, 80_000);
    assert_eq!(l.cost_basis, 0.0);

    // Lỗ vượt trần tự kích hoạt công tắc ngắt
    l.record_fill(Side::Buy, 9_000, 200);
    l.record_fill(Side::Sell, 8_000, 200); // -200_000 -> ròng -120_000 < -100_000
    assert!(l.kill_switch);
    println!("Thí nghiệm 2 OK: cost_basis đảo chiều & tự ngắt lỗ ròng {} chuẩn xác!", l.realized_pnl);
}
```

### Thí nghiệm 3: Tín hiệu Sổ lệnh (`imbalance`, `micro_price`) & Cửa sổ Trượt $O(1)$ (`StatsWindow`)

Thí nghiệm thứ ba minh hoạ tính toán `imbalance` và `micro_price` trên sổ lệnh bất đối xứng, kiểm chứng cơ chế trả `None` cho sổ rỗng, xác nhận phép tính phương sai mẫu Bessel trong $O(1)$ qua `StatsWindow`, và kiểm tra lớp chắn `var.max(0.0)` trước `50` mẫu phẳng giá trị lớn `1_000_000.0` (điều kiện dễ gây triệt tiêu thảm khốc sinh `NaN` nếu không chặn).

```rust
use std::collections::VecDeque;

fn imbalance(bid_qty: u64, ask_qty: u64) -> f64 {
    let tot = bid_qty + ask_qty;
    if tot == 0 { 0.0 } else { (bid_qty as f64 - ask_qty as f64) / tot as f64 }
}

fn micro_price(bid_px: i64, bid_qty: u64, ask_px: i64, ask_qty: u64) -> Option<f64> {
    let tot = bid_qty + ask_qty;
    if tot == 0 { None } else { Some((bid_px as f64 * ask_qty as f64 + ask_px as f64 * bid_qty as f64) / tot as f64) }
}

struct StatsWin {
    vals: VecDeque<f64>,
    cap: usize,
    total: f64,
    sum_sq: f64,
}

impl StatsWin {
    fn new(cap: usize) -> Self { Self { vals: VecDeque::with_capacity(cap), cap, total: 0.0, sum_sq: 0.0 } }
    fn push(&mut self, x: f64) {
        if self.vals.len() == self.cap && let Some(old) = self.vals.pop_front() {
            self.total -= old;
            self.sum_sq -= old * old;
        }
        self.vals.push_back(x);
        self.total += x;
        self.sum_sq += x * x;
    }
    fn mean(&self) -> f64 { if self.vals.is_empty() { 0.0 } else { self.total / self.vals.len() as f64 } }
    fn variance(&self) -> f64 {
        let n = self.vals.len() as f64;
        if n < 2.0 { return 0.0; }
        ((self.sum_sq - self.total * self.total / n) / (n - 1.0)).max(0.0)
    }
    fn z_score(&self, x: f64) -> Option<f64> {
        let sd = self.variance().sqrt();
        if sd < 1e-9 { None } else { Some((x - self.mean()) / sd) }
    }
}

fn main() {
    assert!((imbalance(900, 100) - 0.8).abs() < 1e-9);
    let mp = micro_price(10_050, 900, 10_052, 100).unwrap();
    assert!((mp - 10_051.8).abs() < 1e-9);
    assert_eq!(micro_price(10_050, 0, 10_052, 0), None);

    let mut flat = StatsWin::new(50);
    for _ in 0..50 { flat.push(1_000_000.0); }
    assert!(flat.variance() >= 0.0 && flat.variance() < 1e-3);
    assert_eq!(flat.z_score(1_000_000.0), None);

    let mut w = StatsWin::new(5);
    for x in [2.0, 4.0, 4.0, 4.0, 5.0] { w.push(x); }
    assert!((w.mean() - 3.8).abs() < 1e-9);
    assert!((w.variance() - 1.2).abs() < 1e-9);
    println!("Thí nghiệm 3 OK: micro_price={mp:.3}, variance={:.2}, bảo vệ triệt tiêu số âm ổn định!", w.variance());
}
```

### Thí nghiệm 4: Arbitrage Thống kê theo Cặp (`PairArb`) — Khởi động, Chốt lời & Cắt lỗ $4\sigma$

Thí nghiệm thứ tư kiểm chứng đủ bốn giai đoạn của máy trạng thái `PairArb`: giữ nguyên `Hold` trong `20` nhịp làm đầy cửa sổ, mở đúng một vị thế `OpenLongB` khi chênh lệch dương vừa ngưỡng ($2 < z < 4$), đóng vị thế chốt lời khi chênh lệch co về vùng trung tâm (`< 0.5`), và mở `OpenLongA` rồi lập tức kích hoạt `Close` cắt lỗ khi độ lệch giãn cực đoan vượt `stop_threshold` (`4.0σ`).

```rust
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sig { OpenLongA, OpenLongB, Close, Hold }

struct Win { vals: VecDeque<f64>, cap: usize, total: f64, sum_sq: f64 }
impl Win {
    fn new(cap: usize) -> Self { Self { vals: VecDeque::with_capacity(cap), cap, total: 0.0, sum_sq: 0.0 } }
    fn push(&mut self, x: f64) {
        if self.vals.len() == self.cap && let Some(old) = self.vals.pop_front() {
            self.total -= old; self.sum_sq -= old * old;
        }
        self.vals.push_back(x); self.total += x; self.sum_sq += x * x;
    }
    fn is_full(&self) -> bool { self.vals.len() == self.cap }
    fn z(&self, x: f64) -> Option<f64> {
        let n = self.vals.len() as f64;
        if n < 2.0 { return None; }
        let sd = ((self.sum_sq - self.total * self.total / n) / (n - 1.0)).max(0.0).sqrt();
        if sd < 1e-9 { None } else { Some((x - self.total / n) / sd) }
    }
}

struct MiniPair { beta: f64, win: Win, entry: f64, exit: f64, stop: f64, open: Option<Sig> }
impl MiniPair {
    fn update(&mut self, pa: i64, pb: i64) -> Sig {
        let spread = pa as f64 - self.beta * pb as f64;
        let warm = self.win.is_full();
        let z = self.win.z(spread);
        self.win.push(spread); // Luôn đẩy SAU khi tính z-score!
        let Some(z) = z.filter(|_| warm) else { return Sig::Hold; };
        match self.open {
            None if z > self.entry => { self.open = Some(Sig::OpenLongB); Sig::OpenLongB }
            None if z < -self.entry => { self.open = Some(Sig::OpenLongA); Sig::OpenLongA }
            Some(_) if z.abs() > self.stop || z.abs() < self.exit => { self.open = None; Sig::Close }
            _ => Sig::Hold,
        }
    }
}

fn main() {
    let mut arb = MiniPair { beta: 1.0, win: Win::new(20), entry: 2.0, exit: 0.5, stop: 4.0, open: None };
    for i in 0..20 { assert_eq!(arb.update(10_000 + (i % 3), 10_000), Sig::Hold); }
    assert_eq!(arb.update(10_004, 10_000), Sig::OpenLongB); // Giãn vừa (2 < z < 4) -> mở bán A mua B
    assert_eq!(arb.update(10_001, 10_000), Sig::Close);     // Hồi quy về trung bình -> chốt lời!
    assert_eq!(arb.update(10_000, 10_004), Sig::OpenLongA); // Giãn ngược chiều -> mở mua A bán B
    assert_eq!(arb.update(10_000, 10_050), Sig::Close);     // Giãn cực đoan (> stop) -> cắt lỗ gãy quan hệ!
    println!("Thí nghiệm 4 OK: warm-up, mở đơn vị thế, hồi quy chốt lời & cắt lỗ 4-sigma!");
}
```

### Thí nghiệm 5: Bẫy Cược Quá Kelly, Cân Bằng Biến Động & Đánh Giá Đường Vốn (`measure_risk`)

Thí nghiệm cuối cùng mô phỏng trực tiếp `100` ván cược có xác suất thắng thật $55\%$ ($f^* = 10\%$): đối chiếu giữa dùng $1/4$ Kelly (`2,5%`) và cược gấp đôi ($20\%$, sinh ra khi ước lượng nhầm $p = 60\%$), chứng minh định lượng rằng cược quá Kelly đưa tăng trưởng về dưới mức gốc (`0.986x` so với `1.245x` ở $1/4$ Kelly). Thí nghiệm đồng thời kiểm tra cơ chế kẹp trọng số tại `1.0` của cân bằng biến động và phép đo `ratio_drawdown = 50%` trên đỉnh ngay trước cú sụt.

```rust
fn kelly(p: f64, b: f64) -> f64 {
    if b <= 0.0 { 0.0 } else { ((p * b - (1.0 - p)) / b).max(0.0) }
}

fn size_vol(capital: i64, target_vol: f64, asset_vol: f64, price: i64) -> i64 {
    if asset_vol <= 0.0 || price <= 0 { 0 } else { ((capital as f64 * (target_vol / asset_vol).min(1.0)) / price as f64) as i64 }
}

fn ratio_dd_and_sharpe(curve: &[i64]) -> (i64, f64, f64) {
    let mut peak = curve[0];
    let (mut dd, mut rdd) = (0i64, 0.0f64);
    for &v in curve {
        peak = peak.max(v);
        dd = dd.max(peak - v);
        if peak > 0 { rdd = rdd.max((peak - v) as f64 / peak as f64); }
    }
    let deltas: Vec<f64> = curve.windows(2).map(|w| (w[1] - w[0]) as f64).collect();
    let n = deltas.len() as f64;
    let mean = deltas.iter().sum::<f64>() / n;
    let sd = (deltas.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0)).sqrt();
    (dd, rdd, if sd < 1e-12 { 0.0 } else { mean / sd })
}

fn main() {
    // Chứng minh định lượng bẫy cược quá Kelly khi p thật = 0.55 (f* = 0.10)
    let sim = |f: f64| -> f64 {
        let mut cap = 1.0f64;
        for step in 0..100 {
            let win = (step % 20) < 11; // chính xác 55% thắng đều
            cap *= if win { 1.0 + f } else { 1.0 - f };
        }
        cap
    };
    let f_star = kelly(0.55, 1.0);
    let quarter = f_star * 0.25;
    let double = f_star * 2.0; // Khi ước lượng nhầm p = 0.60 thay vì 0.55!
    assert!(sim(double) < 1.01 && sim(quarter) > sim(double));
    assert_eq!(size_vol(1_000_000, 0.40, 0.05, 100), 10_000); // Không đòn bẩy ngầm

    let (dd, rdd, _) = ratio_dd_and_sharpe(&[100, 50, 1_000]);
    assert_eq!(dd, 50);
    assert!((rdd - 0.50).abs() < 1e-9);
    println!("Thí nghiệm 5 OK: 1/4 Kelly={:.3}x > 2x Kelly={:.3}x; ratio_dd={:.0}%!", sim(quarter), sim(double), rdd * 100.0);
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch77/src/main.rs](./code/ch77/src/main.rs))**: Triển khai trọn vẹn cả sáu khu vực cấu trúc bằng Rust 2024 thuần `std` (`0` phụ thuộc ngoài, không `#[allow(dead_code)]`, tương thích đa nền tảng và `wasm32-wasip1`) kèm **`46` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch77` và `cargo test -p ch77` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test -D warnings code/ch77/src/main.rs`).

### Giải phẫu Kiến trúc Crate `ch77` & Bất biến Kỹ thuật

Crate [code/ch77/src/main.rs](./code/ch77/src/main.rs) tổ chức thành `6` phần gắn kết chặt chẽ trên cùng đường dữ liệu, được bảo vệ bởi `46` unit tests:

1. **Khu vực 1 — Cổng rủi ro trước giao dịch (`Side`, `RejectReason`, `RiskLimits`, `RiskGate`)**:
   - Đóng gói `8` lớp kiểm tra tuần tự trong `check_inner`, cửa sổ trượt 1 giây dùng `VecDeque<u64>`, cơ chế `trip_kill_switch` / `operator_reset`, và bộ hạch toán `record_fill` tính giá vốn trung bình cho cả ca đảo chiều qua `0`.
   - Được canh gác bởi **`17` unit tests**: xác nhận kiểm tra giá trị, khối lượng/giá không dương, ngón tay béo (kể cả ca miễn trừ `reference_price == 0`), vị thế hai chiều mua/bán, vị thế hiện hành cộng dồn, cửa sổ trượt 1 giây chính xác tới nanosecond, công tắc ngắt không tự tắt, tự ngắt khi lỗ vượt trần, bình quân giá vốn, đảo chiều đặt lại `cost_basis`, lãi bán khống, và đếm số lệnh qua/chặn.
2. **Khu vực 2 — Tín hiệu sổ lệnh & Cửa sổ thống kê (`imbalance`, `micro_price`, `StatsWindow`)**:
   - Cung cấp `imbalance` chuẩn hoá `[-1, 1]`, `micro_price` trả `Option<f64>` tránh chia cho `0`, và `StatsWindow` tính `mean`, `variance`, `stddev`, `z_score` trong $O(1)$ với lá chắn `var.max(0.0)`.
   - Được canh gác bởi **`8` unit tests** (`3` test cho `imbalance`/`micro_price` và `5` test cho `StatsWindow`): kiểm tra biên cân bằng và rỗng, lực đẩy giá vi mô về phía thanh khoản mỏng, tính chính xác trung bình và phương sai mẫu `[2,4,4,4,5]`, trượt bỏ giá trị cũ, chặn triệt tiêu âm trên `[1_000_000.0; 50]`, bảo vệ `n < 2`, và sai số chuẩn hoá `z_score`.
3. **Khu vực 3 — Arbitrage thống kê theo cặp (`PairSignal`, `PairArb`)**:
   - Tính chênh lệch $P_A - \beta P_B$, bảo đảm `z_score` chạy trước `window.push`, giữ im lặng trong pha khởi động, mở tối đa một vị thế (`OpenLongA` hoặc `OpenLongB`), chốt lời khi $\lvert z \rvert < \text{exit\_threshold}$, và cắt lỗ tức thời khi $\lvert z \rvert > \text{stop\_threshold}$.
   - Được canh gác bởi **`5` unit tests**: im lặng khi chưa ấm, vào lệnh khi giãn bất thường, không mở chồng hai vị thế cùng lúc, cắt lỗ khi vượt ngưỡng dừng gãy quan hệ, và công thức `spread` với $\beta$.
4. **Khu vực 4 — Định cỡ vị thế (`kelly_fraction`, `fractional_kelly`, `size_by_volatility`)**:
   - Đóng gói công thức Kelly đầy đủ, Kelly phân đoạn chặn trong `[0.0, 1.0]`, và định cỡ cân bằng biến động chặn đòn bẩy tại `1.0`.
   - Được canh gác bởi **`8` unit tests**: Kelly trả `0` khi không có lợi thế và khi mẫu số `<= 0`, tăng đơn điệu theo lợi thế, khớp giá trị giải tích kinh điển (`0.20` và `0.10`), phân đoạn luôn nhỏ hơn toàn phần, quy mô giảm tỉ lệ nghịch với biến động, và không bao giờ tự tạo đòn bẩy vượt vốn.
5. **Khu vực 5 — Thước đo rủi ro (`RiskMetrics`, `measure_risk`)**:
   - Quét đường vốn một lượt $O(N)$ để trích xuất `total_pnl`, `max_drawdown`, `ratio_drawdown` theo đỉnh trượt, số phiên thắng/thua và `sharpe_ratio` được bảo vệ trước phương sai `0`.
   - Được canh gác bởi **`6` unit tests**: đường vốn tăng đơn điệu không có sụt giảm, tính đúng độ sâu sụt từ đỉnh nội bộ, tỉ lệ sụt giảm dùng đỉnh ngay trước cú sụt trên `[100, 50, 1_000]`, sụt giảm không âm trên chuỗi ngẫu nhiên, đường `smooth` (`6,34`) vượt trội đường `choppy` (`0,18`), và chuỗi siêu ngắn (`0`, `1`, `2` điểm phẳng) không panic.
6. **Khu vực 6 — Bộ sinh dữ liệu cặp tất định (`gen_price_pair`) & Chương trình minh hoạ (`main`)**:
   - Bộ sinh LCG 64-bit tạo hai chuỗi đồng biến theo một nhân tố chung cộng nhiễu riêng, chạy qua toàn bộ 7 phần trình diễn trong `main()` (như `3.000` điểm cặp vào `99` lần và thoát `99` lần).
   - Được canh gác bởi **`2` unit tests**: cùng hạt giống sinh dữ liệu trùng khớp từng bit và tương quan Pearson của hai chuỗi vượt `0,8`.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi cài đặt cổng rủi ro và tính toán thống kê trong Rust 2024, ranh giới nghiêm ngặt giữa số nguyên chính xác (`Price = i64`, `Quantity = i64`) với số dấu phẩy động (`f64`), cũng như quyền sở hữu các biến thể lỗi và bộ đệm `VecDeque`, sẽ khiến `rustc` phát hiện sớm những sai sót từng dễ gây lỗi âm thầm ở ngôn ngữ khác:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Runtime | Nguyên nhân trong hệ thống chiến lược & rủi ro | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0308** | ``expected `f64`, found `i64` `` | Chia trực tiếp hai số nguyên tick (`(price - reference).abs() / reference`) rồi gán vào biến `f64` để kiểm tra ngón tay béo hoặc tính phần trăm. | Ép kiểu từng vế sang `f64` **trước** phép chia: `(price - reference).abs() as f64 / reference as f64` (tránh chia nguyên cắt cụt về `0`!). |
| **E0507** | ``cannot move out of `*timestamps` which is behind a shared reference`` | So khớp `&RejectReason` rồi cố giải tham chiếu lấy sở hữu một trường không cài `Copy` (như `VecDeque<u64>` hoặc `String`). | Dùng `ref` / Match Ergonomics để mượn `&timestamps` đọc tại chỗ, hoặc gọi `.clone()` có chủ đích ngoài đường nóng. |
| **E0596** | ``cannot borrow `gate` as mutable, as it is not declared as mutable`` | Gọi `gate.check(...)`, `gate.record_fill(...)`, `window.push(...)` hay `arb.update(...)` trên biến khai báo `let gate = ...` thiếu `mut`. | Khai báo `let mut gate = ...` tại nơi giữ quyền sở hữu trạng thái đang tiến hoá theo thời gian. |
| **E0382** | `use of moved value: reason` | Đưa biến `RejectReason` vào hàm tiêu thụ theo giá trị (`log_reject(reason)`) rồi lại tiếp tục `match reason` hoặc trả về ở nhánh sau. | Thiết kế hàm ghi nhật ký mượn `&RejectReason` hoặc dẫn xuất `Clone` cho các kiểu dữ liệu nhỏ cần lưu vết. |
| **E0499** | ``cannot borrow `*self` as mutable more than once at a time`` | Giữ tham chiếu `&mut self.gate` đồng thời trong khi truyền `&mut self` vào hàm phụ hạch toán hoặc cập nhật đường vốn. | Tách trường con (`&mut self.gate` riêng, `&mut self.equity_curve` riêng) hoặc kết thúc phép mượn trước khi gọi phương thức tiếp theo. |
| **Tràn âm / `NaN` runtime** | `attempt to subtract with overflow` hoặc `z_score = Some(NaN)` | Dùng `u64` để lưu `position` khi bán khống, hoặc lấy `.sqrt()` của phương sai mẫu không chặn `.max(0.0)` trước sai số triệt tiêu IEEE-754. | Luôn dùng `i64` cho vị thế có dấu; luôn viết `var.max(0.0)` và kiểm tra `stddev < 1e-9` trả `None`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã dưới đây tổng hợp ba lỗi biên dịch điển hình nhất khi lập trình cổng rủi ro (`E0308` trộn chia số nguyên tick vào `f64`, `E0507` di chuyển `VecDeque` qua tham chiếu chia sẻ, và `E0596` gọi `record_fill` trên biến bất biến):

```rust,ignore
use std::collections::VecDeque;

#[derive(Debug)]
enum RejectReason {
    FatFinger { deviation_pct: f64 },
    ExceedsOrderRate { timestamps: VecDeque<u64> },
}

struct MiniGate {
    position: i64,
    cost_basis: f64,
}

impl MiniGate {
    fn record_fill(&mut self, price: i64, qty: i64) {
        self.position += qty;
        self.cost_basis = price as f64;
    }
}

fn fat_finger_ratio(price: i64, reference: i64) -> f64 {
    (price - reference).abs() / reference
}

fn inspect_rate_timestamps(reason: &RejectReason) -> VecDeque<u64> {
    match reason {
        RejectReason::ExceedsOrderRate { timestamps } => *timestamps,
        RejectReason::FatFinger { .. } => VecDeque::new(),
    }
}

fn main() {
    let gate = MiniGate { position: 0, cost_basis: 0.0 };
    gate.record_fill(8_400, 100);
    let _ = (
        fat_finger_ratio(8_500, 8_400),
        inspect_rate_timestamps(&RejectReason::FatFinger { deviation_pct: 10.0 }),
    );
}
```

Khi biên dịch bằng `rustc --edition 2024 src/main.rs`, trình biên dịch in ra đầy đủ nguyên nhân và vị trí lỗi như sau:

```text
error[E0308]: mismatched types
  --> src/main.rs:22:5
   |
21 | fn fat_finger_ratio(price: i64, reference: i64) -> f64 {
   |                                                    --- expected `f64` because of return type
22 |     (price - reference).abs() / reference
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ expected `f64`, found `i64`
   |
help: you can convert an `i64` to an `f64`, producing the floating point representation of the integer, rounded if necessary
   |
22 |     ((price - reference).abs() / reference) as f64
   |     +                                     ++++++++

error[E0507]: cannot move out of `*timestamps` which is behind a shared reference
  --> src/main.rs:27:58
   |
27 |         RejectReason::ExceedsOrderRate { timestamps } => *timestamps,
   |                                                          ^^^^^^^^^^^ move occurs because `*timestamps` has type `VecDeque<u64>`, which does not implement the `Copy` trait
   |
help: consider cloning the value if the performance cost is acceptable
   |
27 -         RejectReason::ExceedsOrderRate { timestamps } => *timestamps,
27 +         RejectReason::ExceedsOrderRate { timestamps } => timestamps.clone(),
   |

error[E0596]: cannot borrow `gate` as mutable, as it is not declared as mutable
  --> src/main.rs:34:5
   |
34 |     gate.record_fill(8_400, 100);
   |     ^^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
33 |     let mut gate = MiniGate { position: 0, cost_basis: 0.0 };
   |         +++
```

Hãy đặc biệt cảnh giác với dòng gợi ý `= help:` ở lỗi **`E0308`** phía trên! Trình biên dịch gợi ý máy móc cách làm cho kiểu dữ liệu khớp nhau là `((price - reference).abs() / reference) as f64`. Nếu bạn áp dụng gợi ý đó nguyên xi, chương trình biên dịch xanh mượt **nhưng lại mang một lỗi logic chết người**: phép chia số nguyên `(8_500 - 8_400) / 8_400 = 100 / 8_400` bị cắt cụt về **`0`** trước khi ép sang `0.0` — vô hiệu hoá hoàn toàn chức năng phát hiện ngón tay béo! Cách sửa đúng bắt buộc phải chuyển cả tử số lẫn mẫu số sang `f64` **trước** khi thực hiện phép chia: `(price - reference).abs() as f64 / reference as f64`. Còn với `E0507`, trên đường nóng ta nên giữ chữ ký trả về tham chiếu `&VecDeque<u64>` (hoặc `usize` số lượng phần tử) thay vì nhân bản heap qua `.clone()`.

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 Điểm cốt lõi cần ghi nhớ

1. **Cổng rủi ro trước lệnh không có đường vòng**: `RiskGate::check` phải nằm trên đường nóng với thứ tự chốt từ rẻ & nghiêm trọng nhất (`kill_switch`) tới phức tạp hơn (`VecDeque` cửa sổ trượt), và `operator_reset()` không được phép xoá bỏ kiểm tra lỗ trần ngày nếu `realized_pnl` vẫn âm quá giới hạn.
2. **Giá vốn trung bình phải xử lý đúng ca đảo chiều**: Vị thế ròng cần biểu diễn bằng `i64`; khi lệnh ngược chiều đi xuyên qua `0`, phải chốt lãi lỗ phần đóng theo `cost_basis` cũ rồi đặt lại `cost_basis` bằng mức giá vừa khớp cho phần dư vị thế mới.
3. **Vi giá dùng trọng số ngược & cửa sổ thống kê phải chống `NaN`**: Khối lượng dày bên mua đẩy `micro_price` lên sát giá bán; `StatsWindow` cập nhật trong $O(1)$ nhưng phải kẹp `var.max(0.0)` trước sai số triệt tiêu số thực và `PairArb` bắt buộc tính `z_score` trước `push`, luôn đi kèm ngưỡng cắt lỗ khi quan hệ đồng liên kết gãy.
4. **Kelly toàn phần là bẫy thực chiến**: Sai số nhỏ trong ước lượng xác suất thắng biến `full Kelly` thành cược quá mức kéo tốc độ tăng trưởng về `0` hoặc âm — luôn dùng Kelly phân đoạn ($\frac{1}{4}$–$\frac{1}{2}$ Kelly) và kẹp trọng số biến động ở `1.0` để cấm đòn bẩy ngầm.
5. **Sụt giảm tối đa quan trọng hơn lợi nhuận trên giấy**: Phải đo `ratio_drawdown` theo đỉnh trượt ngay trước cú sụt, và luôn đánh giá cặp `sharpe_ratio` cùng `max_drawdown` để bảo đảm chiến lược đủ êm cho nhà đầu tư bám trụ tới đích.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ điều chỉnh Rủi ro Thích ứng `AdaptiveRisk` gắn với `RiskGate`)**:
   Hạn mức tĩnh chỉ hợp với điều kiện bình thường. Hãy xây dựng `pub struct AdaptiveRisk` bọc `base_limits: RiskLimits` của crate `ch77` kèm `scale: f64` (khởi tạo `1.0`), `win_streak: u32`, `loss_streak: u32`:
   - Cài đặt `record(&mut self, pnl: i64)` với cơ chế bất đối xứng: **thu nhanh** sau `3` phiên lỗ liên tiếp (nhân `scale` với `0.7`, không giảm quá sàn `0.25`), và **nới chậm** sau `5` phiên lãi liên tiếp (nhân `scale` với `1.1`, không vượt trần `1.0`).
   - Cài đặt `scaled_limits(&self) -> RiskLimits` nhân các hạn mức tiền/vị thế/tốc độ theo `scale` (giữ `max_orders_per_second >= 1` và **giữ nguyên `fat_finger_threshold`**).
   - Viết `#[test]` và `fn main()` tích hợp với `RiskGate::new(adaptive.scaled_limits())` để chứng minh sau 3 phiên lỗ liên tiếp, trần vị thế bị siết xuống `70%` và chặn được lệnh từng hợp lệ trước đó.

2. **Bài tập 2 (Trung bình — Tổ hợp Đa Tín hiệu & Phát hiện Dư thừa `SignalBlend`)**:
   Cộng hai tín hiệu có tương quan gần `1,0` thực chất chỉ là cược gấp đôi vào cùng một ý tưởng. Sử dụng `imbalance` và `micro_price` của crate `ch77`:
   - Xây dựng `pub struct SignalBlend { pub names: Vec<String>, pub weights: Vec<f64>, pub history: Vec<Vec<f64>> }`.
   - Cài đặt `new(names, weights)`, `blend(&mut self, values: &[f64]) -> f64` (ghi nhận lịch sử và chuẩn hoá theo $\sum \lvert w_i \rvert$), `correlation(&self, i: usize, j: usize) -> Option<f64>` (hệ số tương quan Pearson trên phần chung `n >= 2`), và `redundant_pairs(&self, threshold: f64) -> Vec<(&str, &str, f64)>`.
   - Viết `#[test]` và `fn main()` đưa dòng `imbalance`, độ lệch `micro_price - mid`, và một tín hiệu trực giao luân phiên vào `SignalBlend`, xác minh `redundant_pairs(0.80)` chỉ đích danh cặp `("imbalance", "micro_dev")`.

3. **Bài tập 3 (Nâng cao — Động cơ Chiến lược Có Cổng Bảo Vệ `GuardedStrategyEngine`)**:
   Kết nối toàn bộ ba lớp của crate `ch77` thành một vòng lặp giao dịch hoàn chỉnh trên dữ liệu cặp từ `gen_price_pair`:
   - Xây dựng `pub struct GuardedStrategyEngine` gồm `arb: PairArb`, `gate: RiskGate`, `capital: i64`, `target_vol: f64`, `asset_vol: f64`, `equity_curve: Vec<i64>`, `blocked_signals: u64`.
   - Cài đặt `step(&mut self, price_a: Price, price_b: Price, now_ns: u64) -> Option<Result<(), RejectReason>>`: cập nhật `arb`, xác định quy mô mở lệnh bằng `size_by_volatility` (hoặc đóng sạch `gate.position.abs()` khi gặp `PairSignal::Close`), **bắt buộc đi qua `self.gate.check(...)`** trước khi gọi `record_fill`, và ghi nhận giá trị tài sản theo thị trường (*mark-to-market*) vào `equity_curve`.
   - Cài đặt `metrics(&self) -> RiskMetrics` dùng `measure_risk`. Viết `#[test]` và `fn main()` xác minh bất biến $\lvert \text{position} \rvert \le \text{max\_position}$ trên `300` bước dữ liệu và kiểm chứng một `RiskGate` siết chặt (`max_position = 5`) chặn sạch tín hiệu mở vị thế quá cỡ (`blocked_signals > 0`, `position == 0`).

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy lưu `base_limits: RiskLimits` trong `AdaptiveRisk` và tính `scaled_limits(&self)` trực tiếp từ `base_limits` nhân với `self.scale` (không nhân tích luỹ đệ quy lên giới hạn đã thu gọn để tránh trôi sai số làm tròn số nguyên!). Giữ `fat_finger_threshold` nguyên vẹn vì ngưỡng gõ nhầm giá thị trường là thuộc tính của sàn, không đổi theo chuỗi thắng thua của tài khoản.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub struct AdaptiveRisk {
    pub base_limits: RiskLimits,
    pub scale: f64,
    pub win_streak: u32,
    pub loss_streak: u32,
}

impl AdaptiveRisk {
    pub fn new(base_limits: RiskLimits) -> Self {
        Self {
            base_limits,
            scale: 1.0,
            win_streak: 0,
            loss_streak: 0,
        }
    }

    pub fn record(&mut self, pnl: i64) {
        if pnl > 0 {
            self.win_streak += 1;
            self.loss_streak = 0;
            // Nới CHẬM: cần 5 lần thắng liên tiếp mới tăng 10%
            if self.win_streak >= 5 {
                self.scale = (self.scale * 1.1).min(1.0);
                self.win_streak = 0;
            }
        } else if pnl < 0 {
            self.loss_streak += 1;
            self.win_streak = 0;
            // Thu NHANH: 3 lần thua liên tiếp là cắt 30% xuống tối thiểu 0.25
            if self.loss_streak >= 3 {
                self.scale = (self.scale * 0.7).max(0.25);
                self.loss_streak = 0;
            }
        }
    }

    pub fn scaled_limits(&self) -> RiskLimits {
        RiskLimits {
            max_order_value: ((self.base_limits.max_order_value as f64) * self.scale) as i64,
            max_position: ((self.base_limits.max_position as f64) * self.scale) as i64,
            max_daily_loss: ((self.base_limits.max_daily_loss as f64) * self.scale) as i64,
            max_orders_per_second: (((self.base_limits.max_orders_per_second as f64) * self.scale)
                as u32)
                .max(1),
            fat_finger_threshold: self.base_limits.fat_finger_threshold,
        }
    }
}

#[test]
fn exercise_1_adaptive_risk_shrinks_fast_and_caps_risk_gate() {
    let base = RiskLimits {
        max_order_value: 10_000_000,
        max_position: 1_000,
        max_daily_loss: 100_000,
        max_orders_per_second: 20,
        fat_finger_threshold: 0.10,
    };
    let mut adaptive = AdaptiveRisk::new(base);
    for _ in 0..3 {
        adaptive.record(-5_000);
    }
    assert!((adaptive.scale - 0.7).abs() < 1e-9);
    let tighter = adaptive.scaled_limits();
    assert_eq!(tighter.max_position, 700);
    assert!((tighter.fat_finger_threshold - 0.10).abs() < 1e-9);

    let mut gate = RiskGate::new(tighter);
    assert!(matches!(
        gate.check(Side::Buy, 8_400, 800, 8_400, 1_000_000_000),
        Err(RejectReason::ExceedsPosition {
            position_after: 800,
            limit: 700
        })
    ));

    // Phải cần 5 phiên thắng liên tiếp mới nới nhẹ 10% (0.7 * 1.1 = 0.77)
    for _ in 0..5 {
        adaptive.record(5_000);
    }
    assert!((adaptive.scale - 0.77).abs() < 1e-9);

    // Sàn 0.25 ngăn hệ thống tự tắt hoàn toàn về 0
    for _ in 0..30 {
        adaptive.record(-1_000);
    }
    assert!((adaptive.scale - 0.25).abs() < 1e-9);
}

fn main() {
    let mut adaptive = AdaptiveRisk::new(RiskLimits::default());
    for _ in 0..3 {
        adaptive.record(-10_000);
    }
    let lim = adaptive.scaled_limits();
    println!(
        "Bài tập 1 OK: scale={:.2}, max_position={} (cắt giảm 30% sau 3 phiên lỗ)",
        adaptive.scale, lim.max_position
    );
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Trong `blend`, ghi từng giá trị `values[i]` vào `self.history[i]` rồi chia tổng tích có dấu `values.iter().zip(&self.weights).map(|(v, w)| v * w).sum::<f64>()` cho tổng độ lớn trọng số `self.weights.iter().map(|w| w.abs()).sum()`. Trong `correlation`, kiểm tra mẫu số `var_a < 1e-18 || var_b < 1e-18` để trả về `None` an toàn khi tín hiệu đứng yên.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct SignalBlend {
    pub names: Vec<String>,
    pub weights: Vec<f64>,
    pub history: Vec<Vec<f64>>,
}

impl SignalBlend {
    pub fn new(names: Vec<String>, weights: Vec<f64>) -> Self {
        assert_eq!(names.len(), weights.len(), "số tên và trọng số phải khớp");
        let n = names.len();
        Self {
            names,
            weights,
            history: vec![Vec::new(); n],
        }
    }

    pub fn blend(&mut self, values: &[f64]) -> f64 {
        for (i, v) in values.iter().enumerate() {
            if i < self.history.len() {
                self.history[i].push(*v);
            }
        }
        let weight_sum: f64 = self.weights.iter().map(|w| w.abs()).sum();
        if weight_sum == 0.0 {
            return 0.0;
        }
        values
            .iter()
            .zip(&self.weights)
            .map(|(v, w)| v * w)
            .sum::<f64>()
            / weight_sum
    }

    pub fn correlation(&self, i: usize, j: usize) -> Option<f64> {
        let (a, b) = (self.history.get(i)?, self.history.get(j)?);
        let n = a.len().min(b.len());
        if n < 2 {
            return None;
        }
        let mean_a = a[..n].iter().sum::<f64>() / n as f64;
        let mean_b = b[..n].iter().sum::<f64>() / n as f64;
        let (mut cov, mut var_a, mut var_b) = (0.0, 0.0, 0.0);
        for k in 0..n {
            let (da, db) = (a[k] - mean_a, b[k] - mean_b);
            cov += da * db;
            var_a += da * da;
            var_b += db * db;
        }
        if var_a < 1e-18 || var_b < 1e-18 {
            return None;
        }
        Some(cov / (var_a * var_b).sqrt())
    }

    /// Các cặp tín hiệu quá giống nhau kèm tên gọi — không tạo đa dạng hoá thật.
    pub fn redundant_pairs(&self, threshold: f64) -> Vec<(&str, &str, f64)> {
        let mut out = Vec::new();
        for i in 0..self.history.len() {
            for j in (i + 1)..self.history.len() {
                if let Some(r) = self.correlation(i, j)
                    && r.abs() > threshold
                {
                    out.push((self.names[i].as_str(), self.names[j].as_str(), r));
                }
            }
        }
        out
    }
}

#[test]
fn exercise_2_signal_blend_detects_redundant_orderbook_signals() {
    let mut sb = SignalBlend::new(
        vec!["imbalance".into(), "micro_dev".into(), "mean_rev".into()],
        vec![0.4, 0.4, 0.2],
    );
    let mid = 8_405.0;
    for step in 0..20u64 {
        let bid_q = 1_000 + (step % 5) * 2_000;
        let ask_q = 10_000 - bid_q;
        let imb = imbalance(bid_q, ask_q);
        let micro_dev = micro_price(8_400, bid_q, 8_410, ask_q).unwrap() - mid;
        let ortho = if step % 2 == 0 { 1.0 } else { -1.0 };
        let combined = sb.blend(&[imb, micro_dev / 5.0, ortho]);
        assert!(combined.is_finite());
    }
    let pairs = sb.redundant_pairs(0.80);
    assert_eq!(pairs.len(), 1);
    assert_eq!((pairs[0].0, pairs[0].1), ("imbalance", "micro_dev"));
    assert!(pairs[0].2 > 0.99);
}

fn main() {
    let mut sb = SignalBlend::new(
        vec!["imbalance".into(), "micro_dev".into()],
        vec![0.5, 0.5],
    );
    for q in [1_000u64, 3_000, 7_000, 9_000] {
        let imb = imbalance(q, 10_000 - q);
        let dev = micro_price(8_400, q, 8_410, 10_000 - q).unwrap() - 8_405.0;
        let _ = sb.blend(&[imb, dev / 5.0]);
    }
    println!("Bài tập 2 OK: cặp dư thừa = {:?}", sb.redundant_pairs(0.8));
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Ở mỗi bước `step(price_a, price_b, now_ns)`: nếu `PairSignal::Close` xuất hiện nhưng vị thế hiện tại `self.gate.position == 0` (vì lệnh mở trước đó đã bị cổng rủi ro chặn), ta không gửi lệnh đóng thừa (`None`). Với lệnh hợp lệ qua được `self.gate.check(...)`, gọi ngay `self.gate.record_fill(...)`, sau đó tính lãi chưa chốt `unrealized = ((price_a as f64 - self.gate.cost_basis) * self.gate.position as f64) as i64` để đẩy giá trị tài sản ròng vào `equity_curve`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct GuardedStrategyEngine {
    pub arb: PairArb,
    pub gate: RiskGate,
    pub capital: i64,
    pub target_vol: f64,
    pub asset_vol: f64,
    pub equity_curve: Vec<i64>,
    pub blocked_signals: u64,
}

impl GuardedStrategyEngine {
    pub fn new(arb: PairArb, gate: RiskGate, capital: i64, target_vol: f64, asset_vol: f64) -> Self {
        Self {
            arb,
            gate,
            capital,
            target_vol,
            asset_vol,
            equity_curve: vec![capital],
            blocked_signals: 0,
        }
    }

    pub fn step(&mut self, price_a: Price, price_b: Price, now_ns: u64) -> Option<Result<(), RejectReason>> {
        let sig = self.arb.update(price_a, price_b);
        let entry_qty = || size_by_volatility(self.capital, self.target_vol, self.asset_vol, price_a).max(1);
        let desired = match sig {
            PairSignal::OpenLongA => Some((Side::Buy, entry_qty())),
            PairSignal::OpenLongB => Some((Side::Sell, entry_qty())),
            PairSignal::Close if self.gate.position != 0 => {
                let side = if self.gate.position > 0 { Side::Sell } else { Side::Buy };
                Some((side, self.gate.position.abs()))
            }
            PairSignal::Close | PairSignal::Hold => None,
        };

        let outcome = desired.map(|(side, qty)| {
            let res = self.gate.check(side, price_a, qty, price_a, now_ns);
            if res.is_ok() {
                self.gate.record_fill(side, price_a, qty);
            } else {
                self.blocked_signals += 1;
            }
            res
        });

        let unrealized = if self.gate.position != 0 {
            ((price_a as f64 - self.gate.cost_basis) * self.gate.position as f64) as i64
        } else {
            0
        };
        self.equity_curve.push(self.capital + self.gate.realized_pnl + unrealized);
        outcome
    }

    pub fn metrics(&self) -> RiskMetrics {
        measure_risk(&self.equity_curve)
    }
}

#[test]
fn exercise_3_guarded_engine_routes_every_trade_through_risk_gate() {
    let (pa, pb) = gen_price_pair(300, 2024, 1.5);
    let gate = RiskGate::new(RiskLimits {
        max_order_value: 2_000_000,
        max_position: 100,
        max_daily_loss: 50_000,
        ..Default::default()
    });
    let mut engine = GuardedStrategyEngine::new(PairArb::new(1.5, 40, 1.8, 0.4, 4.0), gate, 1_000_000, 0.05, 0.20);
    for (i, (&a, &b)) in pa.iter().zip(&pb).enumerate() {
        let _ = engine.step(a, b, 1_000_000_000 + (i as u64) * 100_000_000);
        assert!(engine.gate.position.abs() <= engine.gate.limit.max_position);
    }
    assert_eq!(engine.equity_curve.len(), 301);
    assert!(engine.metrics().max_drawdown >= 0);

    let tight_gate = RiskGate::new(RiskLimits {
        max_position: 5,
        max_daily_loss: 50_000,
        ..Default::default()
    });
    let mut tight_engine =
        GuardedStrategyEngine::new(PairArb::new(1.5, 40, 1.8, 0.4, 4.0), tight_gate, 1_000_000, 0.10, 0.20);
    for (i, (&a, &b)) in pa.iter().zip(&pb).enumerate() {
        let _ = tight_engine.step(a, b, 1_000_000_000 + (i as u64) * 100_000_000);
        assert_eq!(tight_engine.gate.position, 0);
    }
    assert!(tight_engine.blocked_signals > 0);
}

fn main() {
    let (pa, pb) = gen_price_pair(250, 2024, 1.5);
    let gate = RiskGate::new(RiskLimits {
        max_order_value: 2_000_000,
        max_position: 100,
        max_daily_loss: 50_000,
        ..Default::default()
    });
    let mut engine = GuardedStrategyEngine::new(PairArb::new(1.5, 40, 1.8, 0.4, 4.0), gate, 1_000_000, 0.05, 0.20);
    for (i, (&a, &b)) in pa.iter().zip(&pb).enumerate() {
        let _ = engine.step(a, b, 1_000_000_000 + (i as u64) * 100_000_000);
    }
    let m = engine.metrics();
    println!(
        "Bài tập 3 OK: passed={}, blocked={}, max_dd={}, sharpe={:.2}",
        engine.gate.orders_passed, engine.blocked_signals, m.max_drawdown, m.sharpe_ratio
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Martin Thompson et al. — *LMAX Disruptor: High Performance Alternative to Bounded Queues* (2011) & Gil Tene — *HdrHistogram / How NOT to Measure Latency*.
2. Nasdaq / CME Group — *ITCH 5.0 / OUCH / SBE Binary Market Data Protocol Specifications*.
3. Haydn Adams et al. — *Uniswap v2/v3 Core Whitepaper* (`x * y = k` AMM) & Philip Daian et al. — *Flash Boys 2.0: MEV and Consensus Instability* (IEEE S&P, 2020).
