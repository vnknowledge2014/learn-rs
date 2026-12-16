# Chương 85: Hệ sinh thái HFT tích hợp — Nối mọi mảnh thành một hệ chạy được (Integrated HFT Ecosystem)

## Giới thiệu & Mục tiêu học tập

Trong thực tế kỹ thuật giao dịch tần suất cao (HFT — *High-Frequency Trading*), một định kiến tốn kém nhất của các đội ngũ mới vào nghề là tin rằng: nếu từng thành phần riêng lẻ — bộ đo độ trễ, sổ lệnh giới hạn, bộ phát lại phiên, cổng quản trị rủi ro và bộ định giá AMM — đều đã vượt qua kiểm thử đơn vị, thì ghép chúng lại sẽ lập tức cho ra một hệ thống vận hành đúng. Kinh nghiệm sản xuất chứng minh điều ngược lại: **năm mảnh chạy đúng riêng lẻ hoàn toàn có thể ghép thành một hệ thống sai nghiêm trọng**. Những lỗi đắt giá nhất không nằm bên trong từng hàm toán học cô lập, mà bùng phát đúng tại **đường nối giữa các tầng** — nơi dữ liệu thị trường biến thành ảnh chụp, ý định biến thành lệnh đang bay qua độ trễ mạng, và lệnh khớp ở một sàn kích hoạt phòng vệ ở sàn kia.

Ba sự cố điển hình ngoài công nghiệp cho thấy cái giá phải trả khi thiếu bất biến tích hợp đầu–cuối:

1. **Thảm họa Knight Capital (01/08/2012 — mất 440 triệu USD trong 45 phút)**: Khi triển khai phần mềm mới lên tám máy chủ định tuyến lệnh, một máy chủ còn sót mã cũ đã kích hoạt thuật toán *Power Peg* không đồng bộ với lớp kiểm soát phơi nhiễm hiện hành. Hệ thống đẩy hàng triệu lệnh mua–bán chéo nhau lên sàn NYSE trước khi trạng thái khớp kịp quay về cập nhật bộ đếm vị thế — minh họa tàn khốc cho tình huống các phép kiểm riêng lẻ không nhìn thấy **tổng phơi nhiễm đang bay và đang treo** trên toàn hệ thống.
2. **Rủi ro chân lẻ (*Leg Risk*) trong Arbitrage CEX–DEX (giai đoạn bùng nổ DeFi 2020–2024)**: Nhiều bàn giao dịch kết nối sàn sổ lệnh tập trung (**CLOB** — *Central Limit Order Book*) với sàn phi tập trung dùng bể thanh khoản tự động (**AMM** — *Automated Market Maker*) từng phát đồng thời cả hai chân lệnh khi thấy chênh lệch giá. Trên thực tế, chân trên bể AMM khớp tức thì `100%` khối lượng theo đường cong $x \cdot y = k$, trong khi chân trên sổ lệnh truyền thống có thể bị hủy hoặc chỉ khớp một phần vì thanh khoản biến mất trong khoảng `50` micro-giây lệnh đang trên đường truyền. Khoản chênh lệch còn lại lập tức biến một chiến lược "phi rủi ro" thành vị thế đầu cơ một chiều không phòng vệ.
3. **Báo giá treo tự bóp cổ & Mất tỉ lệ thụ động (*Passive Ratio Collapse*)**: Một nhà tạo lập thị trường (*Market Maker*) gửi cặp giá mới mỗi `1` mili-giây nhưng thiếu chính sách rút báo giá cũ theo tuổi hoặc thiếu đường ưu tiên cho lệnh hủy sẽ nhanh chóng tích tụ hàng nghìn lệnh treo, đẩy tổng phơi nhiễm chạm trần và khiến cổng rủi ro từ chối tới hơn `99%` lệnh mới. Ngược lại, nếu chiến lược tính giá quanh vi giá (*micro-price*) với biên mục tiêu rộng hơn độ rộng sổ lệnh thực tế mà không kẹp giá, báo giá sẽ cắt qua sổ biến nhà tạo lập thành người **trả** chênh lệch thay vì **thu** chênh lệch.

Chương này đóng vai trò điểm hội tụ của toàn bộ cụm kiến thức hạ tầng giao dịch từ [Chương 74](./chuong_74.md) đến [Chương 78](./chuong_78.md), kết hợp chặt chẽ cùng nền tảng khớp lệnh CLOB ở [Chương 69](./chuong_69.md), thiết kế sở hữu và mượn tách trường ở [Chương 05](./chuong_05.md)–[Chương 08](./chuong_08.md), đa hình động qua `dyn Trait` ở [Chương 12](./chuong_12.md)–[Chương 13](./chuong_13.md), tính tất định của `BTreeMap` ở [Chương 29](./chuong_29.md)–[Chương 30](./chuong_30.md), kiểm thử bất biến ở [Chương 55](./chuong_55.md) và làm tiền đề trực tiếp cho phần kiểm định định lượng tiến ở [Chương 84](./chuong_84.md) (mọi thuật ngữ chuẩn hóa Việt–Anh tra cứu tại [Bảng thuật ngữ](./GLOSSARY.md)).

Kiến trúc hệ sinh thái hợp nhất trong crate [code/ch85/src/main.rs](./code/ch85/src/main.rs) kết nối bảy tầng xử lý khép kín theo một vòng lặp nhân quả duy nhất:

```text
nguồn phiên (RecordedSession) ──► bộ phát lại (VirtualClock, ReplaySpeed)
                                       │
                           ┌───────────┴───────────┐
                           ▼                       ▼
                   sàn TRUYỀN THỐNG          sàn CHUỖI KHỐI
                   (LitVenue: FIFO)          (ChainVenue: x·y = k)
                           └───────────┬───────────┘
                                       ▼
                         ảnh chụp hợp nhất (MarketSnapshot)
                                       ▼
                        đa chiến lược (&mut [Box<dyn Strategy>])
                                       ▼
                      cổng rủi ro đặt chỗ (RiskGate + 3 tầng)
                                       ▼
                    OMS có độ trễ (InFlightOrder xếp theo arrivals)
                                       ▼
                    thực thi & phòng vệ ──► Position, Metrics, Histogram
```

Bảng dưới đây ánh xạ bảy tầng kiến trúc vào các cấu trúc dữ liệu và hàm cốt lõi bên trong [code/ch85/src/main.rs](./code/ch85/src/main.rs):

| Tầng kiến trúc | Vai trò tích hợp trong hệ sinh thái | Thành phần chính trong [code/ch85/src/main.rs](./code/ch85/src/main.rs) |
|---|---|---|
| **1. Thời gian & Phát lại** | Cấp nguồn thời gian ảo duy nhất; từ chối sự kiện lùi; nén thời gian tường bất biến | `VirtualClock`, `ReplaySpeed`, `RecordedSession`, `SessionEvent`, `generate_session` |
| **2. Mô hình Độ trễ** | Mô phỏng trễ chiều đi/về kèm nhiễu đuôi tất định theo hạt giống | `LatencyModel`, `hash64` (`splitmix64`), `hash_in_range` |
| **3. Sàn Truyền thống** | Sổ lệnh giá–thời gian tất định, theo dõi hàng đứng trước, FIFO & chống tự khớp | `LitVenue`, `OurOrder`, `PriceLevel`, `Fill` |
| **4. Sàn Chuỗi khối** | Bể tích không đổi $x \cdot y = k$, tính giá hiệu dụng và nghịch đảo cho phòng vệ | `ChainVenue`, `SwapError`, `try_swap`, `swap`, `input_for_output` |
| **5. Ảnh chụp & Chiến lược** | Cô lập hoàn toàn chiến lược khỏi tương lai; vận hành tạo lập và chênh lệch giá | `MarketSnapshot`, `Strategy`, `ManagedMaker`, `CrossVenueArb` |
| **6. Quản trị Rủi ro & Vị thế** | Cổng lọc trước lệnh đếm cả hàng treo + hàng bay; hạch toán giá vốn khi đảo chiều | `Intent`, `RejectReason`, `RiskGate`, `Position` |
| **7. Điều phối & Đo lường** | Xếp hàng lệnh đang bay, rút báo giá quá tuổi, phòng vệ khớp và kiểm tra bất biến | `Ecosystem`, `InFlightOrder`, `Metrics`, `LatencyHistogram` |

Toàn bộ thiết kế xoay quanh **ba bất biến bắt buộc** được canh gác bằng `53` bài kiểm thử đơn vị tất định trong crate:
1. **Tính tất định (*Determinism*)**: Hai lần chạy với cùng phiên và hạt giống — bất kể phát lại ở tốc độ thực, `×1000` hay không giới hạn — phải sinh ra nhật ký lệnh và vị thế trùng khớp từng bit.
2. **Tính nhân quả (*Causality*)**: Chiến lược chỉ nhìn thấy `MarketSnapshot` tại thời điểm sự kiện; mọi lệnh gửi đi chịu độ trễ mạng `outbound_ns + jitter` và khớp theo trạng thái sổ/bể tại **thời điểm đến** `arrives_at`.
3. **Bất biến rủi ro & toàn vẹn sổ (*Risk & Book Integrity*)**: Trị tuyệt đối vị thế đỉnh trong toàn phiên không bao giờ vượt hạn mức (`peak_abs_position <= max_position`), vị thế ròng của chiến lược chênh lệch có phòng vệ luôn bằng `0`, và sổ lệnh truyền thống không bao giờ rơi vào trạng thái chéo giá (`!is_crossed()`).

Mục tiêu học tập của chương:
- Thiết kế hệ thống giao dịch hợp nhất kết nối bộ phát lại, sàn truyền thống và bể AMM.
- Bảo toàn tính tất định và ranh giới nhân quả qua đồng hồ ảo, độ trễ hữu hạn và ảnh chụp cô lập.
- Chẩn đoán và triệt tiêu năm lỗi tích hợp kinh điển giữa động cơ khớp lệnh, chiến lược và cổng rủi ro.
- Áp dụng mô hình đặt chỗ phơi nhiễm ba tầng kết hợp đường ưu tiên cho lệnh hủy khẩn cấp.
- Giải quyết bất đối xứng khớp hai sàn bằng chiến lược phòng vệ theo khối lượng thực khớp.
- Phân biệt tính đúng đắn cơ học của mô phỏng với tính hợp lệ kinh tế của con số lãi lỗ tổng hợp.

---

## Hình tượng hóa đời sống

Trước khi bóc tách từng struct và vòng lặp trong `Ecosystem`, hãy hình dung toàn bộ **năm lỗi tích hợp** cùng **bẫy bất đối xứng khớp** qua những hệ thống quen thuộc ngoài đời thực. Điểm chung của mọi lỗi này là: người thợ kiểm tra từng bộ phận trên bàn thử nghiệm đều thấy đạt chuẩn, nhưng ngay khi lắp dây chuyền chạy cùng nhau, nhịp thời gian và phản hồi vòng kín lập tức làm sập hệ thống.

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│  NĂM LỖI CHỈ LỘ RA KHI GHÉP MẢNH — BỨC TRANH TOÀN CẢNH HỆ SINH THÁI HFT                         │
│                                                                                                 │
│  ① ĐOÁN CHIỀU TỪ GIÁ  =  GHI SỔ KHO BẰNG CÁCH ĐOÁN ĐẠI TỪ HÓA ĐƠN BÁN LẺ                        │
│     • Lệnh thụ động khớp về, kế toán không lưu chiều Mua/Bán mà nhìn giá để đoán.               │
│     • Thị trường giật nhẹ → đoán ngược dấu → vị thế chạy NGƯỢC chiều thật!                      │
│     • Chữa: Mọi `Fill` MANG SẴN `side: Side` — không bao giờ suy luận lại thứ đã biết.          │
│                                                                                                 │
│  ② KHỚP TRÀN QUA NHIỀU MỨC GIÁ  =  BÁN SẠCH KHO KHI KHÁCH CHỈ ĐẶT MUA ĐÚNG MỘT KỆ HÀNG          │
│     • Lệnh thị trường dư 10 đơn vị cắt qua mức giá 100 → gọi hàm khớp toàn sổ                   │
│     • Nó quét luôn lệnh treo của ta ở mức 99, 98, 97 → 10 đơn vị thành "khớp 200"!              │
│     • Chữa: `fill_ours_at_level` chỉ ăn ĐÚNG mức giá đang cắt và ĐÚNG phần `left`.              │
│                                                                                                 │
│  ③ BÁO GIÁ KHÔNG RÚT  =  ĐĂNG TIN RAO VẶT MỖI PHÚT MÀ KHÔNG BAO GIỜ XÉ TIN CŨ                   │
│     • Nhà tạo lập gửi báo giá mỗi 1 ms → sau 2 giây tích tụ 2.000 lệnh treo trên bảng.          │
│     • Tổng phơi nhiễm chạm trần → cổng rủi ro chặn 99,3% lệnh mới → hệ TỰ BÓP CỔ MÌNH.          │
│     • Chữa: Chính sách rút báo giá quá tuổi (`max_quote_age_ns = 20 ms`) qua đường ưu tiên.     │
│                                                                                                 │
│  ④ CỔNG RỦI RO KHÔNG THẤY LỆNH ĐANG BAY  =  BÁN CÙNG MỘT PHÒNG KHÁCH SẠN 3 LẦN TRONG 1 TÍCH TẮC │
│                                                                                                 │
│     Nhịp t:      Ý định A ──kiểm──► vị thế=0, treo=0 ──► CHO QUA                                │
│                  Ý định B ──kiểm──► vị thế=0, treo=0 ──► CHO QUA (!!)                           │
│                  Ý định C ──kiểm──► vị thế=0, treo=0 ──► CHO QUA (!!)                           │
│     Nhịp t+50µs: Cả ba lệnh tới sàn cùng khớp ──► vị thế vọt 300 khi hạn mức là 100!            │
│     • Mọi hàm kiểm tra đều đã chạy. Mọi hàm đều trả `Ok(())`. Hệ vẫn vỡ!                        │
│     • Chữa: ĐẶT CHỖ `in_flight` NGAY lúc phát, cộng đủ 3 tầng: vị thế + đang treo + đang bay.   │
│                                                                                                 │
│  ⑤ NHÀ TẠO LẬP CẮT QUA SỔ  =  NGƯỜI ĐỔI TIỀN ĐẶT BẢNG GIÁ LỆCH SANG QUẦY ĐỐI DIỆN               │
│     • Muốn ăn chênh lệch 4 tick quanh giá giữa, nhưng sổ thị trường chỉ rộng 1 tick.            │
│     • Giá mua mới đặt ≥ giá bán tốt nhất → tự động biến thành NGƯỜI ĂN GIÁ (trả phí!).          │
│     • Đo được ngay: `passive_ratio` tụt xuống 19% thay vì >80%. Chữa: kẹp giá không cắt sổ.     │
│                                                                                                 │
│  BẤT ĐỐI XỨNG KHỚP  =  NHÀ ĐẤU GIÁ KHÓ TÍNH vs MÁY BÁN HÀNG TỰ ĐỘNG                             │
│     • Sàn AMM (máy bán hàng): LUÔN khớp 100% bất kỳ lúc nào (chỉ thay đổi giá theo độ cong).    │
│     • Sàn sổ lệnh (nhà đấu giá): Có thể TỪ CHỐI hoặc khớp MỘT PHẦN vì người khác mua mất!       │
│     • Nếu gửi cứng cả hai chân: chân AMM khớp 10, chân sổ lệnh khớp 3 → đọng 7 đơn vị rủi ro!   │
│     • Cách chuẩn ngành: Chạy chân KHÔNG CHẮC (Lit) trước, rồi phòng vệ ĐÚNG phần thực khớp.     │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sáu tình huống trên hội tụ về một nguyên tắc thiết kế cốt lõi: **trong hệ thống thời gian thực có độ trễ khác không, trạng thái thế giới luôn tồn tại ở ba thời điểm tách biệt — quá khứ đã xác nhận tại ta (`position`), hiện tại đang chờ trên sàn (`resting`), và tương lai đang di chuyển trên dây cáp (`in_flight`)**. Mọi sai lầm kiến trúc từ đặt quá hạn mức, phơi nhiễm ma, cho tới rủi ro chân lẻ đều nảy sinh khi lập trình viên vô tình coi ba thời điểm đó là một.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Đồng hồ Ảo (`VirtualClock`), Tính Tất định Tuyệt đối & Ranh giới Nhân quả (`LatencyModel`, `MarketSnapshot`)

Ở các hệ thống nghiệp dư, kỹ sư thường đo thời gian trực tiếp bằng `std::time::Instant::now()` hoặc ngủ luồng thật (`thread::sleep`) giữa các sự kiện phát lại. Chỉ cần **một lời gọi đồng hồ hệ thống lạc lõng** lọt vào đường nóng của chiến lược hay bộ điều phối, hai thảm họa xảy ra đồng thời:

1. **Mất tính tất định (*Non-determinism*)**: Chạy lại cùng một tệp ghi phiên hai lần liên tiếp cho ra hai chuỗi lệnh khác nhau tùy theo tải CPU của hệ điều hành, khiến việc tái hiện lỗi sản xuất trở thành bất khả thi.
2. **Đứt gãy giữa tốc độ phát lại và thời gian ảo**: Khi tăng tốc độ phát lại lên `×1000` để kiểm định lại dữ liệu cả tháng trong vài giây, khoảng thời gian `1` mili-giây trên đồng hồ tường bỗng tương đương `1` giây thời gian thị trường — mọi bộ đếm tuổi báo giá (`max_quote_age_ns`) hay cửa sổ trượt tốc độ (`RiskGate`) đều sụp đổ hoàn toàn.

Crate `ch85` giải quyết triệt để vấn đề này bằng hai lớp cách ly cứng:

- **Nguồn thời gian ảo đơn nhất (`VirtualClock`)**: Mọi cấu kiện từ chiến lược, cổng rủi ro, đo tuổi báo giá tới hàng đợi giao lệnh chỉ đọc `clock.now() -> Nanos`. Phương thức `VirtualClock::advance(&mut self, t: Nanos) -> bool` và `RecordedSession::record` đều **từ chối sự kiện có nhãn thời gian nhỏ hơn hiện tại** (`t < self.current`), thay vì âm thầm gọi `.sort()` để che giấu lỗi. Dữ liệu lùi thời gian là dấu hiệu hỏng đường ống thu thập từ card mạng ([Chương 75](./chuong_75.md)); im lặng sắp xếp lại chỉ khiến bộ phát lại nói dối một cách thuyết phục.
- **Nén thời gian tường tách biệt (`ReplaySpeed`)**: Các biến thể `RealTime`, `Fast(u32)` và `Unbounded` chỉ điều chỉnh `wall_delay(virtual_gap_ns)` (thời gian nghỉ giữa hai sự kiện trên máy chủ kiểm định), tuyệt đối không chạm vào `clock.current`. Do đó `replay_speed_does_not_change_results` bảo đảm kết quả chạy ở `Unbounded`, `Fast(1_000)` và `RealTime` khớp nhau chính xác tới từng byte trong `order_log`.

Bên cạnh đồng hồ ảo, tính **nhân quả (*causality*)** đòi hỏi hệ thống mô phỏng hai hiện thực vật lý khắc nghiệt:

1. **Chiến lược mù trước tương lai (`MarketSnapshot`)**: Hàm `Strategy::evaluate(&mut self, snap: &MarketSnapshot, position: Quantity) -> Vec<Intent>` chỉ nhận một bản sao `Copy` gọn nhẹ trên Stack chứa giá mua/bán tốt nhất, vi giá, mất cân bằng sổ và dự trữ bể tại thời điểm hiện tại. Chiến lược **không có tham chiếu tới `RecordedSession`**, không biết chỉ số sự kiện hiện tại và không thể đọc trước sự kiện kế tiếp.
2. **Độ trễ đường truyền & Nhiễu đuôi tất định (`LatencyModel` + `splitmix64`)**: Khi chiến lược phát lệnh tại thời điểm `now`, lệnh không khớp ngay tại `now`. Nó biến thành `InFlightOrder` với nhãn đến `arrives_at = now + self.latency.order_latency(id ^ now)`. Trong `LatencyModel::typical()`, độ trễ chiều gửi là `outbound_ns = 50_000 ns` (`50 µs`) cộng biên độ dao động `jitter_ns = 5_000 ns` trích từ hàm băm trộn bit `splitmix64` (`hash64`). Dùng `hash64(id ^ now) % bound` vừa tạo ra phân phối đều có nhiễu thực tế (tránh co cụm giá trị khi chỉ chia dư thô), vừa giữ **tất định 100%** theo cặp `(id, now)`.
3. **Sắp xếp lại hàng đợi bay theo `(arrives_at, id)`**: Vì hai lệnh phát ra ở cùng thời điểm (hoặc sát nhau) có giá trị `jitter` khác nhau, lệnh phát sau có thể tới sàn sớm hơn lệnh phát trước. Ngay cuối hàm `Ecosystem::publish`, toàn bộ `in_flight` được sắp xếp lại theo khóa `(l.arrives_at, l.id)`. Trong vòng lặp `Ecosystem::run`, trước khi áp dụng sự kiện thị trường mới tại `event.timestamp`, bộ điều phối gọi `deliver_due()` để giao mọi lệnh thỏa `arrives_at <= now` — buộc lệnh phải khớp theo **trạng thái sổ và bể tại thời điểm nó thực sự chạm tới sàn**. Bài kiểm thử `ignoring_latency_changes_everything` chứng minh định lượng rằng chỉ cần đặt `LatencyModel::none()` thay cho `LatencyModel::typical()`, toàn bộ dòng lệnh và khối lượng khớp thay đổi hoàn toàn: bỏ qua độ trễ chính là dạng nhìn trộm tương lai (*look-ahead bias*) tinh vi nhất trong HFT.

Dưới đây là dấu vết thực thi và phân bố bộ nhớ Stack/Heap theo chuẩn Aquascope cho luồng nhân quả từ `publish` tới `deliver_due`:

```text
DẤU VẾT THỰC THI & BỘ NHỚ LUỒNG NHÂN QUẢ (`Ecosystem::run` → `publish` → `deliver_due`)
──────────────────────────────────────────────────────────────────────────────────────────────────
[1] Sự kiện e_k tại timestamp = 1_001_000_000 ns:
    • clock.advance(1_001_000_000) == true
    • Chiến lược nhận `snap: &MarketSnapshot` (Struct `Copy`, 96 B trên Stack; KHÔNG có &RecordedSession!)
    • Phát 2 lệnh tại `sent_at = 1_001_000_000`:
        ├─ id = 1_000_000: hash64(1_000_000 ^ t) % 5_000 = 4_120 ns ─► arrives_at = 1_001_054_120 ns
        └─ id = 1_000_001: hash64(1_000_001 ^ t) % 5_000 = 1_380 ns ─► arrives_at = 1_001_051_380 ns

[2] Trong `Ecosystem::publish` (Heap `VecDeque<InFlightOrder>` được sắp lại theo `(arrives_at, id)`):
    ┌────────────────────────────────────────────────────────────────────────────┐
    │ [0] id=1_000_001 (arrives_at=1_001_051_380) │ [1] id=1_000_000 (1_054_120) │
    └────────────────────────────────────────────────────────────────────────────┘
    (Lệnh #1_000_001 phát SAU nhưng ít nhiễu hơn nên đến sàn TRƯỚC #1_000_000 — hoàn toàn tất định!)

[3] Sự kiện e_{k+1} tại timestamp = 1_001_052_000 ns:
    • clock.advance(1_001_052_000) == true
    • `deliver_due()` kiểm tra đầu hàng đợi `in_flight.front()`:
        ├─ #1_000_001 có 1_001_051_380 <= 1_001_052_000 ─► POP & KHỚP TRƯỚC khi áp dụng e_{k+1}!
        └─ #1_000_000 có 1_001_054_120 >  1_001_052_000 ─► GIỮ LẠI ĐANG BAY (chưa tồn tại với sàn!)
```

---

### 2. Sàn Truyền thống (`LitVenue`): Hàng đợi FIFO, Ba Lỗi Khớp lệnh & Chống Tự khớp (STP)

Động cơ khớp lệnh truyền thống `LitVenue` kết hợp dữ liệu sổ L2/L3 từ [Chương 75](./chuong_75.md) với cơ chế khớp thời gian–giá tại [Chương 69](./chuong_69.md), đồng thời bắt buộc sử dụng **`BTreeMap` thay cho `HashMap`** cho cả `bids`, `asks`, `market_orders`, `market_queues` và `our_orders`. Bởi vì `HashMap` của thư viện chuẩn Rust trộn ngẫu nhiên khóa hash theo từng tiến trình để chống tấn công HashDoS, việc duyệt `HashMap` sẽ phá vỡ thứ tự khớp khi đồng giá hoặc cùng tuổi. Với `BTreeMap`, `bids.iter().next_back()` luôn cho giá mua cao nhất, `asks.iter().next()` luôn cho giá bán thấp nhất, và mọi thứ tự duyệt đều khớp tuyệt đối giữa mọi lần chạy.

Trên đỉnh sổ lệnh, `LitVenue` cung cấp hai tín hiệu định lượng cốt lõi cho nhà tạo lập:
- **Mất cân bằng sổ lệnh (*Order Book Imbalance*)**:
  $$I = \frac{Q_{\text{bid}} - Q_{\text{ask}}}{Q_{\text{bid}} + Q_{\text{ask}}} \in [-1,\, 1]$$
- **Vi giá (*Micro-price*)**: Trọng số **ngược** với khối lượng hai bên đỉnh sổ:
  $$P_{\text{micro}} = \frac{P_{\text{bid}} \cdot Q_{\text{ask}} + P_{\text{ask}} \cdot Q_{\text{bid}}}{Q_{\text{bid}} + Q_{\text{ask}}}$$
  Khi bên mua xếp hàng đông (`Q_bid = 900`, `Q_ask = 100`), bên bán mỏng hơn nhiều nên sắp bị quét sạch trước; trọng số ngược kéo $P_{\text{micro}}$ tiến sát về phía $P_{\text{ask}}$ để phản ánh giá trị công bằng tức thời tốt hơn hẳn trung bình cộng `mid`.

Tuy nhiên, phần giá trị nhất của `LitVenue` nằm ở cách nó sửa chữa **hai lỗi tích hợp** (Lỗi ①, Lỗi ②) cùng **hai cơ chế toàn vẹn sổ** chỉ xuất hiện khi lệnh của ta sống chung với lệnh thị trường:

#### Lỗi ①: Đoán chiều khớp từ giá thay vì mang theo trong `Fill`
Khi lệnh treo của ta được khớp thụ động trong `apply` hoặc `on_market_trade`, một số bản cài đặt chỉ phát sự kiện `Fill { id, price, quantity }` rồi ở tầng `Position` lại suy đoán: *"nếu giá khớp <= mid thì là mua, ngược lại là bán"*. Khi thị trường biến động mạnh qua khoảng trễ `50 µs`, giá tham chiếu `mid` dịch chuyển khiến công thức suy đoán đảo ngược dấu vị thế: lệnh bán lại cộng thành mua! Hậu quả là vị thế thực và vị thế trong `Position` chạy ngược chiều nhau, làm vô hiệu hóa mọi hạn mức của `RiskGate`. Trong `ch85`, cấu trúc `Fill` mang trực tiếp trường `pub side: Side` và `pub aggressive: bool` — không bao giờ suy luận lại dữ liệu vốn đã biết tại điểm sinh lệnh.

#### Lỗi ②: Khớp tràn qua nhiều mức giá khi lệnh thị trường cắt vào lệnh ta
Trong `LitVenue::apply` khi xử lý `EventKind::AddOrder` từ thị trường:
1. Giai đoạn 1 lặp qua các mức đối ứng tốt nhất thỏa điều kiện cắt giá (`Buy` cắt `best_ask`, `Sell` cắt `best_bid`).
2. Tại mức `g`, hàm gọi `consume_market(side.inverse(), g, left)` để tiêu thụ lệnh của thị trường theo FIFO trước.
3. Nếu lệnh thị trường ở mức `g` đã hết (`taken == 0`) nhưng vẫn còn `our_orders` ở mức `g`, lệnh thị trường mới đang xét tiếp tục cắt vào lệnh của ta. **Cạm bẫy chết người**: nếu lúc này gọi một hàm quét toàn sổ đối với `our_orders`, khối lượng dư `left = 10` sẽ ăn luôn cả các lệnh treo của ta ở những mức giá sâu hơn (`99`, `98`, `97`...) — biến `10` đơn vị khớp thành `200` đơn vị! Hàm `fill_ours_at_level(side.inverse(), g, left)` khóa chặt việc khớp trong **đúng một mức giá `g`**, theo thứ tự ưu tiên thời gian `(entered_at, id)`, và không bao giờ vượt quá `bound = left`. Chú ý cách `fill_ours_at_level` thu thập ứng viên vào `candidates: Vec<OurOrder>` và danh sách xóa vào `done: Vec<OrderId>` trước khi sửa `self.our_orders` nhằm thỏa mãn quy tắc vay mượn của Rust (tránh lỗi biên dịch `E0502`).

#### Hai cơ chế toàn vẹn sổ ở đường nóng: Tiêu thụ FIFO một lần & Chống Tự khớp (STP)
Khi **lệnh chủ động của ta** đi vào `LitVenue::place_our_order`:
1. **Tiêu thụ từng lệnh thị trường (`consume_market`) — không chỉ trừ tổng mức giá**: Nếu ở phiên bản ngây thơ, khi ta mua chủ động `30` đơn vị tại mức bán `100` (nơi có lệnh thị trường `#1: 30` và `#2: 30`), ta chỉ trừ `asks[100] -= 30` mà không xóa lệnh `#1` khỏi `market_orders`, thì vài mili-giây sau khi bản tin `CancelOrder { id: 1 }` từ sàn tới, `LitVenue::apply` tìm thấy `#1` vẫn còn trong `market_orders` và trừ thêm `30` nữa — xóa nhầm luôn lệnh `#2` đang sống hợp lệ! Bằng cách giữ `market_queues: BTreeMap<(Side, Price), VecDeque<OrderId>>` và gọi `consume_market`, mỗi lệnh thị trường chỉ bị tiêu thụ **đúng một lần** (được khóa bởi bài test `our_aggressive_fill_consumes_market_orders_exactly_once`).
2. **Chống tự khớp (*Self-Trade Prevention* — STP) và không tạo phơi nhiễm ma**: Trong vòng lặp cắt giá của `place_our_order`, nếu `consume_market` trả về `take == 0` (tức ở mức đối ứng tốt nhất `g` chỉ còn lệnh của **chính ta** ở chiều ngược lại), hàm lập tức `return fill` — **không tự khớp với chính mình** và **hủy bỏ phần dư** thay vì cho nằm lại trên sổ làm sổ chéo (`we_never_trade_against_ourselves`). Đặc biệt, hãy nhìn kỹ cách `Ecosystem::deliver_due` cập nhật `resting_bid`/`resting_ask` ngay sau khi gọi `place_our_order`:
   ```rust
   let rested = self.venue_lit.our_order(l.id).map_or(0, |o| o.remaining);
   let filled: Quantity = fills.iter().map(|f| f.quantity).sum();
   match side {
       Side::Buy => self.resting_bid += rested + filled,
       Side::Sell => self.resting_ask += rested + filled,
   }
   ```
   Tại sao không cộng thẳng `quantity` mà lại cộng `rested + filled`? Bởi nếu một phần của lệnh bị hủy bởi cơ chế STP, phần đó **chưa từng nằm trên sổ** (`rested = 0`, `filled = 0`). Cộng `quantity` sẽ sinh ra **phơi nhiễm treo ma (*phantom resting exposure*)** không bao giờ giảm xuống được, khiến `RiskGate` tích lũy sai lệch vĩnh viễn! Cộng `rested + filled` rồi để vòng lặp `for k in fills { self.apply_fill(k, Venue::Lit); }` trừ đi đúng `filled` giúp `resting_bid` bằng chính xác `rested`.
3. **Vị trí xếp hàng (`queue_ahead`) khi đặt thụ động**: Nếu còn phần dư `left > 0` sau khi ăn qua các mức cắt giá, lệnh nằm chờ trên sổ và ghi lại `queue_ahead = self.qty_at(l.side, l.price)`. Khi có bản tin `EventKind::Traded { price, quantity }`, hàm `on_market_trade` chỉ cho phép lệnh của ta khớp phần khối lượng vượt qua lượng hàng đứng trước (`beyond_queue = quantity - l.queue_ahead`), phản ánh đúng thực tế hàng đợi L3.

```text
DẤU VẾT TRẠNG THÁI `LitVenue`: TIÊU THỤ FIFO ĐƠN LẦN & CHỐNG TỰ KHỚP (`place_our_order`)
──────────────────────────────────────────────────────────────────────────────────────────────────
Trạng thái trước lệnh của ta:
  asks[100] = 60     |  market_queues[(Sell, 100)] = VecDeque [#1, #2]
  market_orders: { #1: (Sell, 100, 30), #2: (Sell, 100, 30) }
  our_orders:    { #8: (Sell, 101, 20) }

[KỊCH BẢN A] Ta gửi Buy #9 @ 100, qty = 30 (`place_our_order`):
  ├─ Crosses asks[100]? Yes (100 >= 100)
  ├─ `consume_market(Sell, 100, 30)`:
  │    ├─ Rút FIFO #1 (30 đơn vị) ─► xóa #1 khỏi `market_orders` & `market_queues`!
  │    └─ `reduce(Sell, 100, 30)` ─► asks[100] còn đúng 30 (tương ứng #2)
  └─ Sau đó bản tin `CancelOrder { id: 1 }` tới: `market_orders.remove(&1)` == None ─► KHÔNG TRỪ KÉP!

[KỊCH BẢN B] Sau khi #2 đã hủy, ta gửi Buy #11 @ 101, qty = 5:
  ├─ Best ask hiện tại = 101 (chỉ có OurOrder #8 của chính ta!)
  ├─ `consume_market(Sell, 101, 5)` trả `take == 0` (vì #8 nằm ở `our_orders`, không nằm ở `market_orders`)
  ├─ Kích hoạt STP: `return fill` ngay ─► #11 KHÔNG tự khớp #8, phần dư 5 BỊ HỦY (không thêm vào sổ!)
  └─ Trong `deliver_due`: `rested = 0, filled = 0` ─► `resting_bid` tăng `0`, KHÔNG sinh phơi nhiễm ma!
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng hiểu biết về nhân quả thời gian ảo và động cơ khớp `LitVenue` qua ba câu hỏi sau:

1. Tại sao trong `RecordedSession::record` và `VirtualClock::advance`, hệ thống lại **trả về `false` để từ chối** sự kiện có `timestamp < current` thay vì tự động sắp xếp lại toàn bộ `events` theo thứ tự tăng dần?
2. Giả sử một bản cài đặt `LitVenue` chỉ lưu tổng khối lượng `asks[price]` cho lệnh thị trường mà không lưu `market_orders` và `market_queues`. Lỗi gì sẽ tích tụ dần trong một phiên giao dịch có `20.000` sự kiện khi chiến lược của ta thực hiện các lệnh chủ động (*aggressive*)?
3. Trong `Ecosystem::deliver_due`, nếu ta thay dòng `self.resting_bid += rested + filled;` thành `self.resting_bid += quantity;` cho một lệnh `Venue::Lit`, hệ thống sẽ chạy đúng trong đa số trường hợp nhưng phát sinh lỗi âm thầm ở kịch bản nào?

- **Phân tích**:
  1. Một sự kiện có nhãn thời gian lùi lại chứng tỏ bộ ghi dữ liệu đầu vào (*feed handler* hoặc bộ ghép luồng đa sàn) đã bị mất đồng bộ đồng hồ hoặc lỗi thứ tự gói tin. Nếu bộ phát lại âm thầm gọi `sort_by_key` sửa thứ tự, mọi sai lệch ở tầng thu thập bị che giấu hoàn toàn và kết quả mô phỏng phản ánh một lịch sử giả tạo chưa từng xảy ra trên dây cáp. Từ chối lùi thời gian buộc kỹ sư phát hiện và xử lý lỗi thu thập ở gốc.
  2. Mỗi khi lệnh chủ động của ta ăn một lệnh thị trường ở mức giá `g`, tổng `asks[g]` đã bị trừ đi phần ta vừa khớp. Nhưng nếu không xóa định danh của lệnh thị trường đó khỏi sổ chi tiết, khi bản tin `CancelOrder { id }` của chính lệnh thị trường ấy đến muộn hơn trong phiên, bộ phát lại sẽ tìm thấy `id` vẫn còn hợp lệ và tiếp tục trừ khối lượng của nó khỏi `asks[g]` **lần thứ hai** — xóa oan thanh khoản của các lệnh thị trường khác đứng sau và khiến sổ lệnh lệch dần khỏi thực tế.
  3. Lỗi phơi nhiễm ma bùng phát ngay khi kích hoạt **chống tự khớp (STP)**! Giả sử ta có một lệnh bán đang treo ở `101`, sau đó gửi lệnh mua `5` đơn vị cũng cắt qua `101`. `place_our_order` chặn tự khớp và hủy phần dư `5` đơn vị ngay lập tức (`rested = 0`, `filled = 0`). Nếu cộng `quantity = 5` vào `resting_bid`, biến `resting_bid` tăng thêm `5` nhưng không hề có lệnh treo nào trên sổ để sau này khớp hoặc hủy nhằm trừ ngược lại — làm `RiskGate` mất vĩnh viễn `5` đơn vị hạn mức mỗi lần xảy ra STP.
</details>

---

### 3. Cổng Rủi ro Ba Tầng (`RiskGate`), Huỷ Lệnh Đường Ưu tiên & Chính sách Rút Báo giá Quá Tuổi

Đây là cụm bài học đắt giá nhất của toàn bộ chương 85 — nơi một cổng rủi ro được viết "rất chặt" khi kiểm thử đơn vị vẫn bị xuyên thủng gấp nhiều lần khi ghép vào luồng phát lệnh theo nhịp của `Ecosystem`.

#### Lỗi ④: Cổng rủi ro mù trước lệnh đang bay — Phơi nhiễm Ba Tầng
Xét tình huống sau: `RiskGate` cấu hình `max_position = 100`. Tại nhịp `t`, vị thế hiện tại là `0`, số lệnh đang treo trên sổ `resting_bid = 0`. Một hoặc nhiều chiến lược đồng loạt phát ra **ba ý định mua** cùng lúc trong `Vec<Intent>`, mỗi ý định `quantity = 50`:
- Nếu `RiskGate` chỉ kiểm tra `position + resting_bid + quantity` dựa trên trạng thái mà `Ecosystem` nhận được từ sàn, thì bởi vì **cả ba lệnh đều chưa tới sàn** (còn `50 µs` nữa mới đến `deliver_due`), trong vòng lặp xử lý của `publish`:
  - Ý định A kiểm tra `0 + 0 + 50 = 50 <= 100` $\to$ `Ok(())`!
  - Ý định B kiểm tra `0 + 0 + 50 = 50 <= 100` $\to$ `Ok(())`!
  - Ý định C kiểm tra `0 + 0 + 50 = 50 <= 100` $\to$ `Ok(())`!
- `50 µs` sau tại `deliver_due`, cả ba lệnh cùng chạm sàn và đều khớp $\to$ vị thế nhảy vọt lên **`150 > 100`**! Mọi phép kiểm đều đã chạy, mọi phép kiểm đều trả hợp lệ, nhưng hạn mức vẫn bị phá vỡ.

Cách khắc phục duy nhất đúng đắn về mặt kiến trúc là tách phơi nhiễm thành **ba tầng rời nhau và đặt chỗ tức thời ngay lúc cho qua**:

$$\text{Phơi nhiễm Mua tối đa} = \text{position} + \text{resting\_bid} + \text{in\_flight\_bid}$$

$$\text{Phơi nhiễm Bán tối đa} = \text{position} - \text{resting\_ask} - \text{in\_flight\_ask}$$

Trong `Ecosystem::publish`:
1. Ta truyền tổng `self.resting_bid + self.in_flight_bid` và `self.resting_ask + self.in_flight_ask` vào `RiskGate::check`.
2. Đáng chú ý, `RiskGate::check` luôn tính **cả hai chiều** `(after_buy, after_sell)` và kiểm tra `after_buy.abs() > self.max_position || after_sell.abs() > self.max_position` — nhờ vậy ngay cả một lệnh mua cũng bị chặn nếu phía bán hiện tại đã chạm trần bất thường.
3. Ngay khi `gate.check(...)` trả `Ok(())`, **trước khi vòng lặp `for y in intents` bước sang ý định kế tiếp**, `publish` lập tức tăng `self.in_flight_bid += quantity` (hoặc `in_flight_ask`). Khi lệnh đến sàn ở `deliver_due`, phần đặt chỗ đó được chuyển giao: `in_flight` giảm đúng `quantity`, và nếu đặt lên `LitVenue`, phần `rested` nằm lại trên sổ chuyển sang `resting`, rồi cuối cùng trừ đi tại `apply_fill` hoặc `cancel_lit_order`.
4. Quan trọng hơn cả: bài test `position_limit_is_never_breached` không chỉ nhìn `position.quantity` ở cuối phiên (vốn có thể đã tự cân bằng về `0`), mà ghi lại **`peak_abs_position`** sau mỗi lần khớp để bảo đảm $\lvert \text{vị thế} \rvert$ không vượt hạn mức tại **bất kỳ nanosecond nào** trong phiên.

#### Lỗi ③ & Đường ưu tiên cho Lệnh Hủy: Chống hệ thống Tự Bóp Cổ Mình
Khi kết nối `ManagedMaker` (báo giá mỗi `1 ms`) với `RiskGate` đặt chỗ ba tầng, một lỗi tích hợp khác lập tức xuất hiện: nếu không có cơ chế tự động rút các báo giá cũ không khớp, sau `2` giây chạy sẽ có `2.000` lệnh treo nằm lại trên sổ. Tổng `resting_bid` và `resting_ask` phình lên hàng chục nghìn đơn vị, khiến `RiskGate` từ chối tới **`99,3%`** các ý định mới — hệ thống tự khóa cứng chính mình!

Giải pháp gồm hai cơ chế đi đôi:
- **Chính sách rút báo giá quá tuổi (`our_orders_older_than`)**: Trước mỗi sự kiện thị trường trong `Ecosystem::run`, bất kỳ lệnh nào của ta có tuổi `now - entered_at > max_quote_age_ns` (`20 ms`) đều bị thu hồi ngay qua `cancel_lit_order`.
- **Hủy đi đường ưu tiên & miễn trừ khỏi `kill_switch`**: Trên sàn thật, hủy lệnh được xử lý ở kênh ưu tiên không phải xếp hàng sau lệnh mới; trong mô hình kiểm soát rủi ro, `Intent::CancelOrder` trong `RiskGate::check` **luôn trả về `Ok(())` ngay lập tức**, kể cả khi `kill_switch_on == true` (`cancels_always_allowed`). Một công tắc ngắt khẩn cấp mà chặn luôn cả đường hủy lệnh là một cái bẫy tử thần khóa chặt tồn kho đang treo trên sổ không thể thoát ra.

#### Lỗi ⑤: Nhà tạo lập cắt qua sổ & Kẹp giá bảo vệ `passive_ratio`
`ManagedMaker` tính giá công bằng quanh `lit_micro_price` (hoặc `lit_mid`), dịch nghiêng theo tồn kho nhằm kéo vị thế về `0`:

$$\text{skew} = \frac{\text{position}}{\text{inventory\_limit}} \cdot \text{skew\_factor} \cdot \text{target\_spread}$$

$$\text{bid\_raw} = \text{round}\!\left(\text{mid} - \frac{\text{target\_spread}}{2} - \text{skew}\right), \qquad \text{ask\_raw} = \text{round}\!\left(\text{mid} + \frac{\text{target\_spread}}{2} - \text{skew}\right)$$

Khi tồn kho đang dương (`position > 0`) hoặc sổ thị trường thu hẹp chỉ còn `1` tick trong khi công thức tính toán đưa `bid_raw >= best_ask` (hoặc `ask_raw <= best_bid`), nếu không có bước **kẹp giá (*quote clamping*)**:
```rust
if let Some(b) = snap.lit_ask {
    bid_price = bid_price.min(b.price - 1);
}
if let Some(m) = snap.lit_bid {
    ask_price = ask_price.max(m.price + 1);
}
```
thì nhà tạo lập vô tình biến thành người ăn giá chủ động (*taker*)! Trong thực nghiệm trên `ch85`, trước khi thêm hai dòng kẹp giá này, chỉ số `passive_ratio()` của nhà tạo lập tụt xuống còn **`19%`** (chủ yếu trả chênh lệch thay vì thu); sau khi kẹp giá, `maker_fills_mostly_passively` vọt lên trên **`80%`** khi chạy đơn lẻ (và đạt `65,6%` khi chạy song song cùng chiến lược chênh lệch giá chủ động `CrossVenueArb`).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm tra mức độ nắm vững kiến trúc quản trị rủi ro ba tầng và cơ chế tạo lập thị trường qua ba câu hỏi sau:

1. Tại sao trong `RiskGate::check`, công thức tính giới hạn vị thế lại kiểm tra **cả hai biến** `after_buy` và `after_sell` ngay cả khi lệnh đang xét chỉ có một chiều (`Side::Buy` hoặc `Side::Sell`)?
2. Điều gì xảy ra nếu ta đặt `max_quote_age_ns = 1_000_000_000_000` (`1.000` giây — tương đương tắt chính sách rút báo giá quá tuổi) trong khi `ManagedMaker` báo giá mỗi `1 ms` và `RiskGate` đếm đủ ba tầng phơi nhiễm?
3. Giả sử sổ thị trường đang có `best_bid = 100`, `best_ask = 101` (rộng đúng `1` tick) và `ManagedMaker` vừa kẹp giá thành `bid = 100`, `ask = 101`. Nếu tồn kho đã chạm hạn mức trên (`position == inventory_limit`), `ManagedMaker` làm gì tiếp theo?

- **Phân tích**:
  1. Giả sử một sự cố trước đó (hoặc việc hạ `max_position` xuống thấp hơn trong phiên) khiến `position - resting_ask` đang âm vượt quá `-max_position`, nhưng chiến lược lại gửi một lệnh `Buy` nhỏ. Nếu chỉ kiểm tra mỗi chiều của lệnh mới (`after_buy`), lệnh đó vẫn lọt qua dù tổng thể tài khoản đang vi phạm hạn mức ở chiều bán treo. Kiểm tra đồng thời cả hai cực `after_buy.abs()` và `after_sell.abs()` bảo đảm mọi trạng thái phơi nhiễm toàn cục đều bị chặn đúng lúc.
  2. Trong `2` giây đầu của phiên, `ManagedMaker` bắn khoảng `2.000` cặp báo giá; phần lớn chưa kịp khớp sẽ nằm lại thành `resting_bid` và `resting_ask`. Với tốc độ cộng dồn `20` đơn vị mỗi mili-giây, chỉ sau vài chục mili-giây phơi nhiễm treo đã chạm trần `max_position = 500`, khiến `RiskGate` chặn tới ~`99%` mọi lệnh mới từ đó trở đi (bao gồm cả các lệnh đóng vị thế hoặc phòng vệ nếu không còn chỗ trống). Hệ thống tự làm tê liệt chính mình mà không hề bị lỗi crash.
  3. Tại nhánh cuối của `ManagedMaker::evaluate`, trước khi đẩy vào `out`, chiến lược kiểm tra riêng điều kiện `if position < self.inventory_limit` cho lệnh mua và `if position > -self.inventory_limit` cho lệnh bán. Khi `position == inventory_limit`, hàng phòng vệ cấp chiến lược tự động **ngừng báo giá mua** nhưng vẫn tiếp tục báo giá bán ở `101` (với phần `skew` kéo nhẹ xuống) để giải phóng tồn kho về `0`.
</details>

---

### 4. Bất đối xứng Khớp Hai Sàn (`Lit` vs `Chain`), Phòng vệ `PlaceHedged`, Kế toán Đảo chiều & Ảo giác Lãi lỗ

Một trong những đóng góp quan trọng nhất của `ch85` là vạch trần ảo giác về "giao dịch chênh lệch giá không rủi ro" khi ghép một sàn sổ lệnh truyền thống (`LitVenue`) với một bể thanh khoản tự động (`ChainVenue`):

| Thuộc tính thực thi | Chân Sàn Truyền thống (`LitVenue`) | Chân Bể AMM (`ChainVenue`) |
|---|---|---|
| **Khả năng bị từ chối / trượt giá** | Có (sổ lệnh đổi trong `50 µs` độ trễ bay) | Không (với `min_out = 0`, công thức luôn khớp) |
| **Khả năng khớp một phần** | Có (thanh khoản ở mức giá giới hạn không đủ) | Không (khớp đủ `100%` khối lượng đưa vào) |
| **Ưu tiên xếp hàng** | Có (FIFO theo mức giá và thời gian đến) | Không (thực thi tức thì khi tới lượt trong khối) |

Nếu đặt cứng cả hai lệnh cùng lúc (mua `10 X` trên `Lit` và bán `10 X` trên `Chain`), khi `Lit` chỉ khớp được `3 X` thì `Chain` vẫn khớp đủ `10 X`, để lại `7 X` vị thế ròng không được phòng vệ — trong thử nghiệm thực tế của chương này, cách làm đó để lại tới **`111` đơn vị** vị thế hở trên một chiến lược tưởng như trung tính!

#### Cơ chế Phòng vệ Theo Khối lượng Đã khớp (`Intent::PlaceHedged` → `apply_fill` → `trade_on_chain`)
Chuẩn công nghiệp mà `CrossVenueArb` và `Ecosystem` cài đặt là **đặt chân không chắc chắn (`Venue::Lit`) trước, gắn cờ `pending_hedge.insert(id, Venue::Chain)`, rồi ngay trong `apply_fill` mới thực thi chân phòng vệ trên bể AMM bằng đúng `k.quantity` vừa thực sự khớp được**. Nhờ thiết kế này, bài test `hedged_arb_stays_flat` kiểm chứng qua `8.000` sự kiện rằng `eco.hedge_count > 0` nhưng `eco.position.quantity == 0` tuyệt đối!

Để phòng vệ chuẩn xác không sót `1` đơn vị X hay sai giá vốn, `trade_on_chain` khắc phục hai cạm bẫy toán học tinh vi của AMM (kế thừa từ [Chương 78](./chuong_78.md)):

1. **Công thức nghịch đảo `input_for_output` (Chặn lỗi đơn vị khi Mua X trên bể)**: Khi cần *bán* `qty` đơn vị $X$ lấy $Y$, ta truyền thẳng `x_in = true`, `amount_in = qty`. Nhưng khi cần *mua đúng* `qty` đơn vị $X$ để phòng vệ cho lệnh bán trên `Lit`, ta không thể đưa `qty` làm lượng $Y$ đầu vào (nếu đưa `10 Y` khi $1\text{ X} = 10.000\text{ Y}$, ta chỉ nhận được ~`0,001 X` trong khi sổ sách lại ghi đã mua `10 X`!). Ta bắt buộc phải giải phương trình ngược tìm lượng $Y$ cần nạp để bể xuất ra đúng `desired_out = qty`:
   $$\Delta y_{\text{in}} = \left\lfloor \frac{\text{reserve\_in} \cdot \text{desired\_out} \cdot 10\,000}{(\text{reserve\_out} - \text{desired\_out}) \cdot (10\,000 - \text{fee\_bps})} \right\rfloor + 1$$
   Hằng số **`+ 1`** ở cuối làm tròn **LÊN** bảo đảm sau khi trừ phí bể và làm tròn xuống trong `try_swap`, lượng $X$ nhận được luôn $\ge$ `desired_out` và không bao giờ vi phạm bất biến $k$ của bể.
2. **Ghi sổ ở giá thực nhận trên bể & Không đặt limit trên chân phòng vệ**: Trong `apply_fill`, `self.trade_on_chain(inverse, k.quantity, None)` truyền `limit: None` vì chân phòng vệ bắt buộc phải chạy để đóng rủi ro; đồng thời `self.position.record(inverse, px, k.quantity)` dùng đúng giá thực nhận `px` từ bể AMM (không phải giá của sàn `Lit`!). Ghi nhầm giá `Lit` cho chân phòng vệ khiến lợi nhuận chênh lệch triệt tiêu về `0` chỉ còn phí.

#### Kế toán Vị thế Đảo chiều (`Position::record`)
Khi hai chiến lược hoặc một lệnh lớn đẩy vị thế băng qua mốc `0` (ví dụ đang mua `+10` ở giá vốn `100`, rồi bán `-15` ở giá `120`), phần `closed = 10` đóng sạch vị thế cũ và chốt lãi `(120 - 100) * 10 = +200`, còn phần dư `-5` **mở một vị thế bán mới với `cost_basis = 120.0`** (`reversal_resets_cost_basis`). Ngược lại, nếu đóng vừa khít về `0` (`full_close_zeroes_cost_basis`), `cost_basis` được xóa sạch về `0.0` để không làm nhiễu lần mở vị thế tiếp theo.

#### Vì sao Con số Lãi/Lỗ Tổng hợp (`2.282.517,0`) Không Đáng tin bằng Bất biến
Khi chạy `cargo run -p ch85`, hệ sinh thái in ra lãi/lỗ lên tới `2.282.517,0` sau `20.000` sự kiện (`2,014` giây ảo). Đừng bao giờ tin con số đó! Lý do nằm ở hàm `generate_session`: bộ sinh phiên chỉ phân bổ `8%` sự kiện cho bể AMM (`PoolSwap`), trong đó `80%` đẩy giá bể hướng về `current_price`. Khoảng trễ và nhịp thưa của bộ kéo giá giả lập này để lại những khe hở chênh lệch rộng hàng trăm điểm cơ bản mà `CrossVenueArb` mặc sức thu hoạch (`1.995` lần phòng vệ!). Khi thử bỏ cơ chế kéo giá đó đi, bể trôi tự do về `9.305` trong khi sổ đứng ở `10.000` và mô hình từng **in ra `35` triệu tiền lãi giả**.

Trên thị trường thật, hàng trăm tổ chức HFT cùng canh khe hở đó và đóng nó lại trong vài trăm nanosecond. Bài học sống còn của [Chương 85](./chuong_85.md) là: **một backtest có thể đúng 100% về mặt cơ học (nhân quả, khớp lệnh, kế toán) nhưng vẫn sai hoàn toàn về mặt kinh tế** nếu thiếu lực cạnh tranh thị trường trong mô phỏng. Giá trị thật sự của hệ thống này nằm ở **các bất biến có thể chứng minh được** (`peak_abs_position <= 500`, `!is_crossed()`, `hedged_arb_stays_flat == 0`, `passive_ratio > 0.8`), chứ không phải con số lãi/lỗ.

Dưới đây là sơ đồ dấu vết trạng thái và bộ nhớ khi một lệnh `PlaceHedged` đi qua ba tầng phơi nhiễm, khớp một phần trên `LitVenue`, và kích hoạt phòng vệ tức thời trên `ChainVenue`:

```text
DẤU VẾT ĐẶT CHỖ BA TẦNG & PHÒNG VỆ THEO KHỐI LƯỢNG KHỚP (`PlaceHedged` 10 X, khớp 7 X)
──────────────────────────────────────────────────────────────────────────────────────────────────
Trạng thái khởi đầu:  position.qty = 0  |  resting_bid = 0  |  in_flight_bid = 0
                      ChainVenue { reserve_x: 2_000_000, reserve_y: 20_000_000_000, fee_bps: 30 }

[1] `publish(PlaceHedged { venue: Lit, side: Buy, price: 10_000, qty: 10, hedge_on: Chain })`:
    ├─ Tách thành `leg = Place(Lit, Buy, 10_000, 10)` và kiểm `RiskGate::check(..., 0 + 0, ...)` -> OK
    ├─ ĐẶT CHỖ NGAY: `in_flight_bid = 10`  |  `pending_hedge.insert(id, Venue::Chain)`
    └─ Đẩy `InFlightOrder { arrives_at: now + 52_340, ... }` vào hàng đợi bay

[2] `deliver_due()` tại `now >= arrives_at`:
    ├─ Giải phóng đặt chỗ bay: `in_flight_bid -= 10`  (= 0)
    ├─ Khớp trên `LitVenue`: giả sử đối ứng chỉ còn 7 X ở giá 10_000 -> `fills = [Fill(Buy, 10_000, 7)]`
    │  (3 X còn lại nằm chờ ở `LitVenue::our_orders` với `remaining = 3`)
    ├─ Chuyển giao đặt chỗ: `resting_bid += rested(3) + filled(7)` (= 10)
    └─ Gọi `apply_fill(Fill(Buy, 10_000, 7), Venue::Lit)`:
         ├─ `position.record(Buy, 10_000, 7)` ──► `position.qty = +7`, `cost_basis = 10_000.0`
         ├─ Thấy `pending_hedge[&id] == Chain` ─► gọi `trade_on_chain(Sell, 7, None)`:
         │    ├─ Chiều `Sell` nạp đúng `7 X`, bể xuất `y_out` Y ─► giá thực `px`
         │    ├─ `position.record(Sell, px, 7)` ──► `position.qty = 0`! (Triệt tiêu rủi ro chân lẻ!)
         │    └─ `hedge_count += 1`, ghi `order_log` với `(now, Chain, Sell, px, 7)`
         └─ Trừ phơi nhiễm khớp Lit: `resting_bid -= 7` (= 3 đúng bằng phần đang treo trên sổ!)
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về mô hình AMM hai sàn, kế toán vị thế và kinh tế học mô phỏng qua ba câu hỏi sau:

1. Trong `ChainVenue::input_for_output`, tại sao công thức lại cộng thêm `+ 1` ở cuối (`Some(numerator / denominator + 1)`) thay vì dùng phép chia nguyên thông thường?
2. Khi chạy `Intent::PlaceHedged`, vì sao `apply_fill` lại truyền `limit: None` vào `self.trade_on_chain(inverse, k.quantity, None)` cho chân phòng vệ trên bể AMM, trong khi lệnh `Intent::Place { venue: Venue::Chain, ... }` trực tiếp lại truyền `Some(price)`?
3. Giả sử một sinh viên bỏ bớt cơ chế kéo giá bể về `current_price` trong `generate_session` để chạy thử, thấy lãi/lỗ tăng vọt từ `2,28` triệu lên `35` triệu và báo cáo rằng *"chiến lược CrossVenueArb siêu lợi nhuận"*. Đâu là sai lầm phương pháp luận trong kết luận này?

- **Phân tích**:
  1. Phép chia số nguyên `numerator / denominator` trong Rust luôn làm tròn **xuống**, nên lượng đầu vào thu được có thể thiếu một phần nhỏ so với mức tối thiểu để bể xuất ra đủ `desired_out` (khi tính lại `try_swap`, đầu ra có thể hụt mất `1` đơn vị thành `desired_out - 1`). Cộng `+ 1` làm tròn **lên** bảo đảm đầu vào luôn đủ để nhận tối thiểu `desired_out` đơn vị, đồng thời giữ nguyên quy tắc làm tròn có lợi cho bể AMM.
  2. Chân phòng vệ trong `PlaceHedged` chỉ kích hoạt **sau khi** chân không chắc chắn (`Lit`) đã thực sự khớp xong và tạo ra vị thế hở trên tài khoản. Nếu lúc này đặt `limit` cứng khiến chân phòng vệ trên AMM bị từ chối khi giá bể vừa nhích nhẹ, tài khoản sẽ lập tức mắc kẹt trong rủi ro chân lẻ một chiều! Ngược lại, một lệnh `Intent::Place` độc lập gửi thẳng lên AMM chưa có chân đối ứng nào đã khớp trước, nên nó phải giữ giới hạn trượt giá `Some(price)` để bảo vệ tài khoản khỏi lệnh mua giá cắt cổ.
  3. Sinh viên đã nhầm lẫn giữa **tính đúng cơ học** và **tính hợp lệ kinh tế**. Trong mô phỏng nhân tạo không có áp lực cạnh tranh từ các arbitrageur khác, hai sàn bị tách rời khỏi quy luật kinh tế và trôi xa nhau tạo ra chênh lệch giả (`10.000` vs `9.305`). Kết quả `35` triệu là **sản phẩm phụ của mô hình thiếu lực cân bằng** (*model artifact*), hoàn toàn vô nghĩa khi dự báo lợi nhuận thật; chỉ các bất biến kỹ thuật (`position.quantity == 0`, không vượt hạn mức, tất định) mới có giá trị kiểm chứng.
</details>

---

### 5. Bảng Đối Chiếu Liên Ngôn Ngữ (`C / C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Khi xây dựng một hệ sinh thái HFT tích hợp đa sàn ở quy mô sản xuất, việc lựa chọn ngôn ngữ quyết định trực tiếp chi phí bảo vệ tính tất định, an toàn khi sửa đổi cấu trúc sổ lệnh và biên độ trễ đuôi dài:

| Tiêu chí hệ thống | `C / C++20` (Sàn khớp & OMS truyền thống) | `Python` (Nghiên cứu & Backtest sự kiện rời rạc) | `Go` (Dịch vụ định tuyến & Gateway DEX) | `Rust 2024` (`ch85` & HFT/DeFi thế hệ mới) |
|---|---|---|---|---|
| **Tính tất định của Sổ & Phát lại** | `std::map` theo thứ tự khóa, nhưng `std::unordered_map` không ổn định; dễ dính *Undefined Behavior* khi đọc con trỏ hoặc tràn số có dấu. | `dict` giữ thứ tự chèn từ Python 3.7+, nhưng vòng lặp sự kiện dễ phụ thuộc vào `time.time()` hoặc các thư viện tính toán C/NumPy ngoài tầm kiểm soát. | Duyệt `map` trong Go bị **ngẫu nhiên hóa thứ tự cố ý** theo đặc tả ngôn ngữ; dễ làm hỏng thứ tự khớp lệnh nếu quên sắp lại trước khi duyệt. | `BTreeMap` bảo đảm thứ tự khóa tất định 100%; `driftsort` ổn định; không có *Undefined Behavior* ở mã an toàn. |
| **An toàn khi Đột biến Sổ lệnh (`apply`)** | Rất dễ mắc lỗi **treo/vô hiệu hóa con trỏ vòng lặp (*iterator invalidation*)** nếu xóa phần tử khỏi `std::map`/`std::vector` ngay trong lúc đang duyệt mức giá. | Ném `RuntimeError: dictionary changed size during iteration` tại **runtime** khi vô tình xóa lệnh trong vòng lặp `for`. | Cho phép xóa khóa `map` khi đang `range`, nhưng khó kiểm soát đồng thời cấu trúc `market_orders` và `market_queues` không bị lệch pha. | Bộ kiểm tra mượn (**Borrow Checker**) chặn ngay lúc biên dịch (`E0502`), ép tách pha thu thập ID (`Vec`) rồi mới đột biến (`fill_ours_at_level`). |
| **Quản lý Đa chiến lược & Bố cục Bộ nhớ** | Đa hình qua con trỏ hàm/vtable thô dễ rò rỉ bộ nhớ hoặc lỗi vòng đời khi chiến lược giữ tham chiếu ra ngoài. | Không tốn công viết kiểu nhưng độ trễ từng nhịp tính bằng hàng chục micro-giây và GIL chặn song song thật. | Interface gọn, nhưng bộ gom rác (**GC stop-the-world / pacing**) tạo gai trễ đuôi dài ở p99.9 khó kiểm soát trên đường nóng. | `Vec<Box<dyn Strategy>>` kiểm tra tính tương thích động (`E0038`) lúc biên dịch; `MarketSnapshot`/`OurOrder` cài `Copy` nằm trọn trên Stack, **0 GC**. |
| **Phân tách Thời gian & Cổng Rủi ro** | Phải tự kỷ luật qua quy ước viết code không gọi `clock_gettime`; sai sót tham số truyền ngầm khó ép ở mức kiểu. | Mọi biến đều có thể truy cập ngầm hoặc thay đổi kiểu động, dễ lách kiểm tra hoặc quên đặt chỗ khi gửi hàng loạt. | Cần tự bọc `interface` và trả `(val, error)`, thiếu `enum` tổng đại số có dữ liệu gắn kèm như `EventKind` hay `Intent`. | `MarketSnapshot` chặn truy cập tương lai ngay ở **chữ ký trait**; `match` bắt buộc vét cạn mọi biến thể `EventKind`, `Intent`, `RejectReason`. |
| **Số học Hai sàn (`Lit` vs `Chain`)** | `int64_t` có tràn số là UB; phải dùng phần mở rộng `__int128` không chuẩn cho tính toán bể AMM. | `int` vô hạn không tràn nhưng chậm gấp `50–100×` và cấp phát heap cho từng phép toán trung gian. | Phải cấp phát `math/big.Int` trên heap khi tính tích $x \cdot y$ cho bể lớn, tạo rác heap liên tục. | Kiểu nguyên thủy `i64` (vị thế có dấu) và `u128` (dự trữ AMM) chạy trực tiếp trên thanh ghi CPU với `saturating_sub` chống tràn âm. |

#### Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust` (`✅`) cho Hệ sinh thái Tích hợp

1. **Suy đoán chiều lệnh khớp từ biến động giá tham chiếu**:
   - ❌ **Đối mẫu**: Chỉ trả về `Fill { id, price, quantity }` rồi để `Position` tự đoán `Buy`/`Sell` bằng cách so sánh `price` với `mid_price` tại thời điểm nhận thông báo khớp.
   - ✅ **Chuẩn mực**: Đính kèm trực tiếp `side: Side` và `aggressive: bool` ngay trong cấu trúc `Fill` khi khớp lệnh; không bao giờ suy luận lại dữ liệu mình đã nắm chắc từ lúc khởi tạo.
2. **Cổng rủi ro chỉ cộng vị thế đã khớp và lệnh đang treo**:
   - ❌ **Đối mẫu**: Gọi `RiskGate::check(&intent, pos, resting_bid, resting_ask, ...)` lặp qua nhiều ý định trong cùng một nhịp mà không đặt chỗ phần đang trên đường truyền.
   - ✅ **Chuẩn mực**: Duy trì bộ đếm đặt chỗ `in_flight_bid`/`in_flight_ask`, kiểm tra tổng đủ ba tầng `position + resting + in_flight`, tăng đặt chỗ ngay sau khi duyệt từng ý định trong `publish`, và chuyển giao đúng phần `rested + filled` tại `deliver_due`.
3. **Đột biến cấu trúc sổ `LitVenue` ngay bên trong vòng lặp duyệt tham chiếu**:
   - ❌ **Đối mẫu**: Dùng con trỏ hoặc cố vừa lặp `self.our_orders.values()` vừa gọi `self.reduce(...)` và `self.our_orders.remove(...)` — gây lỗi `E0502` trong Rust hoặc lỗi mất dữ liệu âm thầm trong C++.
   - ✅ **Chuẩn mực**: Tách thành hai pha rõ rệt: pha đọc thu thập danh sách ứng viên hoặc mã lệnh (`candidates` / `done` / `stale`) vào `Vec`, rồi pha ghi mới thực hiện giảm mức giá và xóa khỏi `BTreeMap`.
4. **Đặt cứng hai chân song song cho Arbitrage giữa CLOB và AMM**:
   - ❌ **Đối mẫu**: Phát đồng thời `Intent::Place(Lit)` và `Intent::Place(Chain)` cho cùng một tín hiệu chênh lệch, hoặc hạch toán chân phòng vệ AMM theo giá của sàn `Lit` và truyền nhầm `quantity` X làm lượng $Y$ đầu vào.
   - ✅ **Chuẩn mực**: Đóng gói ý định thành `Intent::PlaceHedged { venue: Lit, ..., hedge_on: Chain }`, chờ chân không chắc khớp trước rồi mới gọi `trade_on_chain` dùng `input_for_output` và ghi sổ `Position` ở đúng giá thực nhận trên bể.
5. **Chặn lệnh hủy ở `RiskGate` hoặc cho lệnh hủy xếp hàng theo độ trễ gửi**:
   - ❌ **Đối mẫu**: Đưa `CancelOrder` đi qua kiểm tra `kill_switch_on` và dồn vào hàng chờ gửi sau cùng với báo giá mới — khiến tồn kho bị khóa cứng khi xảy ra sự cố.
   - ✅ **Chuẩn mực**: Miễn trừ tuyệt đối `Intent::CancelOrder` trong `RiskGate::check` (`return Ok(())`), xử lý thu hồi báo giá quá tuổi `our_orders_older_than` ngay trên đường ưu tiên ở `Ecosystem::run`, và luôn dùng `BTreeMap` + `VirtualClock` để bảo toàn tái lập tuyệt đối.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ toàn bộ gần `3.000` dòng mã nguồn của crate `ch85` vào một khối đơn nhất khó theo dõi, năm thí nghiệm ngắn dưới đây bóc tách từng cơ chế tích hợp cốt lõi thành các chương trình **Rust 2024 thuần `std`** chạy độc lập. Bạn có thể biên dịch và kiểm chứng từng bước để nhìn tận mắt từng lỗi tích hợp bộc lộ và cách sửa chữa hoạt động ra sao trước khi xem cấu trúc hoàn chỉnh của [code/ch85/src/main.rs](./code/ch85/src/main.rs).

### Thí nghiệm 1: Đồng hồ Ảo, Độ trễ Tất định (`splitmix64`) & Hàng đợi Nhân quả

Thí nghiệm đầu tiên chứng minh hai nền tảng của bộ phát lại: `VirtualClock` từ chối mọi bước nhảy lùi thời gian, đồng thời hàng đợi `InFlightOrder` sắp xếp theo `(arrives_at, id)` giữ thứ tự lệnh đến sàn hoàn toàn trùng khớp nhau giữa ba tốc độ phát lại (`Fast(1_000)`, `RealTime` và `Unbounded`), dù nhiễu `splitmix64` có thể làm hai lệnh phát ra cùng nhịp tới sàn theo thứ tự đảo ngược.

```rust
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, Default)]
struct VirtualClock { current: u64 }
impl VirtualClock {
    fn advance(&mut self, t: u64) -> bool {
        if t < self.current { return false; }
        self.current = t;
        true
    }
}

#[derive(Debug, Clone, Copy)]
enum ReplaySpeed { RealTime, Fast(u32), Unbounded }
impl ReplaySpeed {
    fn wall_delay(&self, gap_ns: u64) -> u64 {
        match self {
            ReplaySpeed::RealTime => gap_ns,
            ReplaySpeed::Fast(n) => gap_ns / (*n).max(1) as u64,
            ReplaySpeed::Unbounded => 0,
        }
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InFlight { arrives_at: u64, id: u64 }

fn simulate_replay(speed: ReplaySpeed, events: &[u64]) -> Vec<(u64, u64)> {
    let mut clock = VirtualClock::default();
    let mut queue: VecDeque<InFlight> = VecDeque::new();
    let mut delivered = Vec::new();
    let mut next_id = 1u64;

    for &ts in events {
        if !clock.advance(ts) { continue; }
        let _wall_sleep = speed.wall_delay(ts); // nén thời gian tường, không đụng thời gian ảo
        while queue.front().is_some_and(|o| o.arrives_at <= clock.current) {
            let o = queue.pop_front().unwrap();
            delivered.push((o.arrives_at, o.id));
        }
        // Mỗi nhịp phát 2 lệnh chịu nhiễu tất định khác nhau
        for _ in 0..2 {
            let id = next_id;
            next_id += 1;
            let lat = 50_000 + (splitmix64(id ^ clock.current) % 5_000);
            queue.push_back(InFlight { arrives_at: clock.current + lat, id });
        }
        let mut v: Vec<_> = queue.drain(..).collect();
        v.sort_by_key(|o| (o.arrives_at, o.id));
        queue = v.into();
    }
    clock.advance(clock.current + 1_000_000);
    while let Some(o) = queue.pop_front() {
        delivered.push((o.arrives_at, o.id));
    }
    delivered
}

fn main() {
    let mut c = VirtualClock { current: 100 };
    assert!(!c.advance(99)); // Từ chối sự kiện lùi thời gian
    let events = [1_000, 30_000, 60_000, 120_000];
    let log_fast = simulate_replay(ReplaySpeed::Fast(1_000), &events);
    let log_real = simulate_replay(ReplaySpeed::RealTime, &events);
    let log_unb  = simulate_replay(ReplaySpeed::Unbounded, &events);
    assert_eq!(log_fast, log_real);
    assert_eq!(log_real, log_unb);
    assert!(log_fast.windows(2).all(|w| w[0].0 <= w[1].0));
    println!("Thí nghiệm 1 OK: {} lệnh đến sàn, trùng khớp 100% ở cả 3 tốc độ!", log_fast.len());
}
```

### Thí nghiệm 2: Động cơ `LitVenue` — Tiêu thụ FIFO Một lần & Chống Tự khớp (STP)

Thí nghiệm thứ hai tái hiện chính xác hai bài học hóc búa trên sổ lệnh `LitVenue`: (1) lệnh chủ động của ta tiêu thụ trực tiếp `mkt_orders` theo hàng đợi FIFO nên khi bản tin hủy lệnh thị trường `#1` tới sau đó, lệnh `#2` đứng sau không bị trừ nhầm lần thứ hai; và (2) khi lệnh mua của ta cắt qua mức giá `101` nơi chỉ còn lệnh bán của **chính ta**, cơ chế chống tự khớp dừng vòng lặp ngay và hủy phần dư thay vì tự khớp hoặc làm chéo sổ.

```rust
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side { Buy, Sell }
impl Side {
    fn inv(self) -> Self { match self { Side::Buy => Side::Sell, Side::Sell => Side::Buy } }
}

#[derive(Default)]
struct MiniBook {
    bids: BTreeMap<i64, i64>,
    asks: BTreeMap<i64, i64>,
    mkt_orders: BTreeMap<u64, (Side, i64, i64)>,
    mkt_queues: BTreeMap<(Side, i64), VecDeque<u64>>,
    our_orders: BTreeMap<u64, (Side, i64, i64)>,
}

impl MiniBook {
    fn map(&mut self, s: Side) -> &mut BTreeMap<i64, i64> {
        match s { Side::Buy => &mut self.bids, Side::Sell => &mut self.asks }
    }
    fn add_lvl(&mut self, s: Side, p: i64, q: i64) {
        if q > 0 { *self.map(s).entry(p).or_insert(0) += q; }
    }
    fn reduce_lvl(&mut self, s: Side, p: i64, q: i64) {
        if let Some(v) = self.map(s).get_mut(&p) {
            *v -= q;
            if *v <= 0 { self.map(s).remove(&p); }
        }
    }
    fn add_market(&mut self, id: u64, s: Side, p: i64, q: i64) {
        self.add_lvl(s, p, q);
        self.mkt_orders.insert(id, (s, p, q));
        self.mkt_queues.entry((s, p)).or_default().push_back(id);
    }
    fn cancel_market(&mut self, id: u64) {
        if let Some((s, p, q)) = self.mkt_orders.remove(&id) {
            self.reduce_lvl(s, p, q);
            if let Some(dq) = self.mkt_queues.get_mut(&(s, p)) {
                dq.retain(|&x| x != id);
            }
        }
    }
    fn consume_market(&mut self, s: Side, p: i64, mut wanted: i64) -> i64 {
        let mut taken = 0;
        let mut dead = Vec::new();
        if let Some(dq) = self.mkt_queues.get(&(s, p)) {
            for &id in dq {
                if wanted <= 0 { break; }
                let left = self.mkt_orders.get(&id).map_or(0, |x| x.2);
                let take = wanted.min(left);
                wanted -= take;
                taken += take;
                if let Some(e) = self.mkt_orders.get_mut(&id) {
                    e.2 -= take;
                    if e.2 <= 0 { dead.push(id); }
                }
            }
        }
        for id in &dead { self.mkt_orders.remove(id); }
        if let Some(dq) = self.mkt_queues.get_mut(&(s, p)) {
            dq.retain(|id| !dead.contains(id));
        }
        self.reduce_lvl(s, p, taken);
        taken
    }
    fn place_ours(&mut self, id: u64, s: Side, p: i64, mut left: i64) -> i64 {
        let mut filled = 0;
        loop {
            if left <= 0 { break; }
            let best = match s {
                Side::Buy => self.asks.keys().next().copied(),
                Side::Sell => self.bids.keys().next_back().copied(),
            };
            let Some(g) = best else { break };
            let crosses = match s { Side::Buy => p >= g, Side::Sell => p <= g };
            if !crosses { break; }
            let take = self.consume_market(s.inv(), g, left);
            if take == 0 {
                // Chỉ còn lệnh của ta ở chiều đối ứng → STP: hủy phần còn lại!
                return filled;
            }
            filled += take;
            left -= take;
        }
        if left > 0 {
            self.add_lvl(s, p, left);
            self.our_orders.insert(id, (s, p, left));
        }
        filled
    }
}

fn main() {
    let mut book = MiniBook::default();
    book.add_market(1, Side::Sell, 100, 30);
    book.add_market(2, Side::Sell, 100, 30);

    // 1. Lệnh mua chủ động ăn đúng 30 của lệnh #1 (FIFO)
    let filled = book.place_ours(9, Side::Buy, 100, 30);
    assert_eq!(filled, 30);
    // 2. Bản tin hủy lệnh #1 tới sau KHÔNG được trừ nhầm lệnh #2
    book.cancel_market(1);
    assert_eq!(book.asks.get(&100).copied(), Some(30));

    // 3. Chống tự khớp (STP): đặt bán của ta tại 101 rồi gửi mua cắt 101
    book.cancel_market(2);
    book.place_ours(10, Side::Sell, 101, 20);
    let self_filled = book.place_ours(11, Side::Buy, 101, 5);
    assert_eq!(self_filled, 0);
    assert!(!book.our_orders.contains_key(&11), "phần dư STP bị hủy, không nằm chờ");
    assert_eq!(book.our_orders.get(&10).unwrap().2, 20);
    println!("Thí nghiệm 2 OK: tiêu thụ FIFO một lần & chống tự khớp (STP) chuẩn xác!");
}
```

### Thí nghiệm 3: Lỗ hổng Đặt chỗ Ba Tầng & Huỷ Lệnh Đường Ưu tiên

Thí nghiệm thứ ba đặt đối diện nhau một cổng rủi ro ngây thơ `NaiveGate` (chỉ kiểm tra `pos + resting_bid + qty`) và mô hình chuẩn `ReservedOms` có đặt chỗ `in_flight_bid`. Khi phát ba ý định mua `50` đơn vị trong cùng một nhịp (`max_pos = 100`), cổng ngây thơ cho cả ba lọt qua (`150 > 100`), trong khi `ReservedOms` chặn đứng ý định thứ ba và vẫn cho phép các lệnh `Cancel` thoát toàn bộ phơi nhiễm kể cả sau khi đã bật `kill_switch`.

```rust
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy)]
enum Action { PlaceBuy { id: u64, qty: i64 }, Cancel { id: u64 } }

struct NaiveGate { max_pos: i64, pos: i64, resting_bid: i64 }
impl NaiveGate {
    fn check(&self, qty: i64) -> bool { (self.pos + self.resting_bid + qty).abs() <= self.max_pos }
}

struct ReservedOms {
    max_pos: i64,
    kill_switch: bool,
    pos: i64,
    resting_bid: i64,
    in_flight_bid: i64,
    resting: BTreeMap<u64, i64>,
    queue: VecDeque<(u64, u64, i64)>, // (arrives_at, id, qty)
}

impl ReservedOms {
    fn publish(&mut self, arrives_at: u64, act: Action) -> bool {
        match act {
            Action::Cancel { id } => {
                // Hủy đi đường ưu tiên: luôn được phép kể cả khi kill_switch bật!
                if let Some(qty) = self.resting.remove(&id) {
                    self.resting_bid = (self.resting_bid - qty).max(0);
                }
                true
            }
            Action::PlaceBuy { id, qty } => {
                if self.kill_switch { return false; }
                let projected = self.pos + self.resting_bid + self.in_flight_bid + qty;
                if projected.abs() > self.max_pos { return false; }
                // ĐẶT CHỖ NGAY khi duyệt, trước ý định tiếp theo trong cùng nhịp!
                self.in_flight_bid += qty;
                self.queue.push_back((arrives_at, id, qty));
                true
            }
        }
    }

    fn deliver_all(&mut self) {
        while let Some((_, id, qty)) = self.queue.pop_front() {
            self.in_flight_bid -= qty;
            self.resting_bid += qty;
            self.resting.insert(id, qty);
        }
    }
}

fn main() {
    let naive = NaiveGate { max_pos: 100, pos: 0, resting_bid: 0 };
    assert_eq!((0..3).filter(|_| naive.check(50)).count(), 3, "cổng ngây thơ cho cả 3 qua -> 150 > 100!");

    let mut oms = ReservedOms {
        max_pos: 100, kill_switch: false, pos: 0, resting_bid: 0, in_flight_bid: 0,
        resting: BTreeMap::new(), queue: VecDeque::new(),
    };
    let accepted: Vec<bool> = (1..=3)
        .map(|id| oms.publish(50_000 + id, Action::PlaceBuy { id, qty: 50 }))
        .collect();
    assert_eq!(accepted, vec![true, true, false]);
    oms.deliver_all();
    assert_eq!((oms.resting_bid, oms.in_flight_bid), (100, 0));

    // Khi bật công tắc ngắt khẩn cấp: lệnh mới bị chặn, nhưng lệnh hủy vẫn rút được phơi nhiễm về 0
    oms.kill_switch = true;
    assert!(!oms.publish(60_000, Action::PlaceBuy { id: 4, qty: 10 }));
    assert!(oms.publish(60_000, Action::Cancel { id: 1 }));
    assert!(oms.publish(60_000, Action::Cancel { id: 2 }));
    assert_eq!(oms.resting_bid, 0);
    println!("Thí nghiệm 3 OK: đặt chỗ 3 tầng chặn burst (100 <= 100) & hủy đường ưu tiên rút hết lệnh treo!");
}
```

### Thí nghiệm 4: Kẹp Giá Tạo lập (`ManagedMaker`), Đo `passive_ratio` & Rút Báo giá Quá Tuổi

Thí nghiệm thứ tư minh họa cùng lúc Lỗi ③ và Lỗi ⑤: khi tồn kho âm kéo công thức báo giá mua vượt lên trên `best_ask`, phiên bản thiếu kẹp giá lập tức biến nhà tạo lập thành người chủ động cắt qua sổ, còn cơ chế kẹp `min(best_ask - 1)` giữ lệnh ở trạng thái thụ động `100%`; đồng thời, bộ dọn báo giá quá tuổi `20 ms` giữ số lệnh treo ổn định ở `21` thay vì phình lên `2.000`.

```rust
use std::collections::BTreeMap;

fn quote_pair(mid: f64, best_bid: i64, best_ask: i64, target_spread: i64, skew: f64, clamp: bool) -> (i64, i64) {
    let half = target_spread as f64 / 2.0;
    let mut bid = (mid - half - skew).round() as i64;
    let mut ask = (mid + half - skew).round() as i64;
    if clamp {
        bid = bid.min(best_ask - 1);
        ask = ask.max(best_bid + 1);
    }
    (bid, ask)
}

fn is_aggressive(bid: i64, ask: i64, best_bid: i64, best_ask: i64) -> bool {
    bid >= best_ask || ask <= best_bid
}

fn main() {
    let (best_bid, best_ask, mid) = (101, 102, 101.5);
    // Khi tồn kho âm nặng làm skew kéo giá mua lên +2 tick: không kẹp giá -> cắt qua best_ask!
    let (raw_bid, raw_ask) = quote_pair(mid, best_bid, best_ask, 2, -2.0, false);
    assert!(is_aggressive(raw_bid, raw_ask, best_bid, best_ask));

    let (clamped_bid, clamped_ask) = quote_pair(mid, best_bid, best_ask, 2, -2.0, true);
    assert!(!is_aggressive(clamped_bid, clamped_ask, best_bid, best_ask));
    assert_eq!((clamped_bid, clamped_ask), (101, 105));

    // Lỗi #3: rút báo giá quá tuổi (> 20 ms) chống tự bóp cổ phơi nhiễm
    let mut resting: BTreeMap<u64, u64> = BTreeMap::new();
    for id in 1..=2_000u64 {
        let now = id * 1_000_000;
        resting.insert(id, now);
        let stale: Vec<u64> = resting
            .iter()
            .filter(|&(_, &t0)| now.saturating_sub(t0) > 20_000_000)
            .map(|(&oid, _)| oid)
            .collect();
        for oid in stale { resting.remove(&oid); }
    }
    assert!(resting.len() <= 21);
    println!("Thí nghiệm 4 OK: kẹp giá chặn cắt sổ & chính sách 20ms giữ lệnh treo = {}!", resting.len());
}
```

### Thí nghiệm 5: Phòng vệ Hai Sàn (`PlaceHedged`), Nghịch đảo AMM (`input_for_output`) & Đảo chiều Vị thế

Thí nghiệm cuối cùng xác minh cơ chế phòng vệ theo khối lượng thực khớp: chân không chắc trên `Lit` khớp một phần `7/10` đơn vị ở `9_950`, chân `Chain` lập tức bán đúng `7` đơn vị và hạch toán ở giá thực nhận trên bể để đưa vị thế ròng về đúng `0`; đồng thời kiểm chứng công thức `input_for_output` làm tròn lên (`+1`) ở chiều mua và phép đặt lại `cost_basis` khi vị thế đảo chiều vượt mốc `0`.

```rust
#[derive(Debug, Clone, Copy)]
struct Pool { rx: u128, ry: u128, fee_bps: u32 }
impl Pool {
    fn try_swap(&self, x_in: bool, amt: u128) -> u128 {
        let (ri, ro) = if x_in { (self.rx, self.ry) } else { (self.ry, self.rx) };
        let eff = amt * (10_000 - self.fee_bps as u128);
        (eff * ro) / (ri * 10_000 + eff)
    }
    fn swap(&mut self, x_in: bool, amt: u128) -> u128 {
        let out = self.try_swap(x_in, amt);
        if x_in { self.rx += amt; self.ry -= out; } else { self.ry += amt; self.rx -= out; }
        out
    }
    fn input_for_output(&self, x_in: bool, desired: u128) -> u128 {
        let (ri, ro) = if x_in { (self.rx, self.ry) } else { (self.ry, self.rx) };
        let num = ri * desired * 10_000;
        let den = (ro - desired) * (10_000 - self.fee_bps as u128);
        num / den + 1 // +1 làm tròn LÊN có lợi cho bể
    }
}

#[derive(Default)]
struct Position { qty: i64, cost: f64, realized: f64 }
impl Position {
    fn record(&mut self, buy: bool, price: i64, qty: i64) {
        let prev = self.qty;
        let d = if buy { qty } else { -qty };
        if prev == 0 || prev.signum() == d.signum() {
            let tot = (prev.abs() + qty) as f64;
            self.cost = (self.cost * prev.abs() as f64 + price as f64 * qty as f64) / tot;
            self.qty = prev + d;
        } else {
            let closed = qty.min(prev.abs());
            self.realized += (price as f64 - self.cost) * closed as f64 * prev.signum() as f64;
            self.qty = prev + d;
            if self.qty.signum() != prev.signum() && self.qty != 0 {
                self.cost = price as f64;
            } else if self.qty == 0 {
                self.cost = 0.0;
            }
        }
    }
}

fn main() {
    let mut pool = Pool { rx: 2_000_000, ry: 20_000_000_000, fee_bps: 30 };
    let mut pos = Position::default();
    let lit_filled = 7i64;
    pos.record(true, 9_950, lit_filled);

    let y_out = pool.swap(true, lit_filled as u128);
    let chain_px = (y_out as f64 / lit_filled as f64).round() as i64;
    pos.record(false, chain_px, lit_filled);
    assert_eq!(pos.qty, 0, "vị thế ròng tuyệt đối = 0!");
    assert!(pos.realized > 0.0);

    let y_needed = pool.input_for_output(false, 7);
    let x_got = pool.swap(false, y_needed);
    assert!(x_got >= 7);

    let mut rev = Position::default();
    rev.record(true, 100, 10);
    rev.record(false, 120, 15);
    assert_eq!(rev.qty, -5);
    assert!((rev.realized - 200.0).abs() < 1e-9);
    assert!((rev.cost - 120.0).abs() < 1e-9);
    println!("Thí nghiệm 5 OK: hedge-on-fill giữ vị thế = 0 (realized={:.1}), đảo chiều chuẩn xác!", pos.realized);
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch85/src/main.rs](./code/ch85/src/main.rs))**: Triển khai trọn vẹn toàn bộ hệ sinh thái tích hợp hai sàn bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài, không `#[allow(dead_code)]`, chạy hoàn toàn tất định) kèm **`53` bài kiểm thử đơn vị**. Chạy từ thư mục `code/` bằng `cargo run -p ch85` và kiểm thử toàn bộ bất biến bằng `cargo test -p ch85` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test -D warnings code/ch85/src/main.rs`).

### Giải phẫu Kiến trúc Crate `ch85` & Bất biến Kỹ thuật

Toàn bộ `2.972` dòng mã nguồn trong [code/ch85/src/main.rs](./code/ch85/src/main.rs) tổ chức thành `13` phân khu chức năng rõ ràng và được bảo vệ bằng `53` bài kiểm thử đơn vị chia làm `9` nhóm bất biến:

1. **Phân khu 1–4 (`Kiểu nền`, `VirtualClock`, `LatencyModel`, `RecordedSession`)**: Định nghĩa các bí danh `Price`, `Quantity` (`i64`), `OrderId`, `Nanos`, đồng hồ ảo chỉ tiến, bộ băm `splitmix64` trộn đều cho `LatencyModel` và nhật ký phiên có kiểm tra thứ tự thời gian (`5` unit tests).
2. **Phân khu 5 (`LitVenue`, `OurOrder`, `Fill`)**: Cài đặt sổ lệnh `BTreeMap` tất định, vi giá, mất cân bằng, `consume_market` FIFO, `fill_ours_at_level` một mức, `our_orders_older_than` rút báo giá cũ, `place_our_order` chống tự khớp, và `on_market_trade` theo dõi hàng đợi `queue_ahead` (`14` unit tests bao gồm các ca hồi quy cho Lỗi ①, Lỗi ② và double-subtracted cancels).
3. **Phân khu 6 (`ChainVenue`, `SwapError`)**: Bể tích không đổi `u128` với `try_swap`, `swap`, `effective_price`, và nghịch đảo `input_for_output` bảo toàn bể (`4` unit tests).
4. **Phân khu 7–8 (`MarketSnapshot`, `Intent`, `Position`, `RiskGate`)**: Ảnh chụp cô lập tương lai, ý định phòng vệ `PlaceHedged`, hạch toán giá vốn khi đảo chiều qua `0`, và cổng rủi ro `7` lý do chặn cộng cả phơi nhiễm đang treo (`10` unit tests).
5. **Phân khu 9–10 (`Strategy`, `ManagedMaker`, `CrossVenueArb`, `LatencyHistogram`, `Metrics`)**: Hai chiến lược đại diện chạy song song, kẹp giá tạo lập không cắt qua sổ, và biểu đồ thùng logarit đo phân vị `p50`/`p99`/`max` cùng `passive_ratio()` và `max_drawdown()` (`9` unit tests).
6. **Phân khu 11–13 (`Ecosystem`, `generate_session`, `main`)**: Bộ điều phối ba tầng phơi nhiễm, hàng đợi bay sắp xếp theo `(arrives_at, id)`, phòng vệ tức thời khi khớp, bộ sinh phiên hai sàn có lực kéo cân bằng và trình diễn `7` bước (`11` unit tests end-to-end chứng minh tất định, bất biến tốc độ phát lại, kiểm tra `peak_abs_position`, độ trễ nhân quả và tính trung tính của chiến lược phòng vệ).

Khi chạy `cargo run -p ch85`, kết quả thực nghiệm quan sát trực tiếp xác nhận mọi bất biến tích hợp của phiên `20.000` sự kiện (`2,014` giây thời gian ảo):

```text
2. PHÁT LẠI Ở NHIỀU TỐC ĐỘ — kết quả PHẢI trùng nhau
   tốc độ             lệnh gửi       khớp       lãi/lỗ
   vô hạn                10136       4409    2282517.0
   ×1000                 10136       4409    2282517.0
   thời gian thực        10136       4409    2282517.0

3. HỆ SINH THÁI ĐẦY ĐỦ — hai sàn, hai chiến lược
   ý định sinh ra     : 10137   |  lệnh gửi đi      : 10136   |  bị chặn : 1 (0.0%)
   số lần khớp        : 4409    |  tỉ lệ thụ động   : 65.6%   |  phòng vệ: 1995
   p50 = p99 = max    : 54999 ns (trung bình 52505 ns)

7. BẤT BIẾN RỦI RO
   |vị thế| lớn nhất trong phiên = 481 ≤ hạn mức 500 : true
   sổ lệnh không chéo   : true
```

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi hợp nhất nhiều thành phần có trạng thái đột biến đan xen như `LitVenue`, `ChainVenue`, `RiskGate` và mảng đa hình `&mut [Box<dyn Strategy>]`, bộ kiểm tra kiểu và trình kiểm tra mượn của `rustc --edition 2024` đóng vai trò lá chắn phát hiện sớm các lỗi kiến trúc ngay lúc biên dịch:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Hiện tượng | Nguyên nhân trong hệ sinh thái HFT tích hợp | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0502`** | ``cannot borrow `*self` as mutable because it is also borrowed as immutable`` | Lặp trực tiếp qua `self.our_orders.iter()` hoặc `self.market_queues.get(...)` rồi gọi `self.reduce(...)` / `self.our_orders.remove(...)` ngay bên trong thân vòng lặp. | Tách thành hai pha: thu thập mã hoặc bản sao vào `Vec` tạm (`candidates`, `done`, `emptied`, `stale`) rồi mới đột biến `BTreeMap` sau vòng lặp. |
| **`E0499`** | ``cannot borrow `*self` as mutable more than once at a time`` | Giữ đồng thời hai tham chiếu trả về từ hai phương thức `&mut self` (như `self.lit_mut()` và `self.pos_mut()`). | Cho phép Rust tách trường (*disjoint field borrows*) bằng cách mượn thẳng `&mut self.venue_lit` và `&mut self.position`, hoặc lấy giá trị cần dùng ra trước khi gọi hàm thứ hai. |
| **`E0038`** | ``the trait `Strategy` is not dyn compatible`` | Khai báo phương thức generic (ví dụ `fn evaluate<T>(&mut self, ...)`) hoặc trả về `Self` trong trait `Strategy` khi dùng `Box<dyn Strategy>`. | Giữ trait *dyn compatible* (trước Rust 1.83 gọi là *object safe*): loại bỏ tham số kiểu generic ở phương thức thuộc trait, truyền cố định `&MarketSnapshot`. |
| **`E0277`** | ``the trait bound `dyn Strategy: Sized` is not satisfied`` | Cố đưa trực tiếp kiểu kích thước động `dyn Strategy` vào `Vec<dyn Strategy>` hoặc struct mặc định yêu cầu `Sized`. | Bọc qua con trỏ sở hữu trên Heap `Vec<Box<dyn Strategy>>` hoặc lát cắt mượn `&mut [&mut dyn Strategy]`. |
| **Mất tất định khi chạy** | Hai lần chạy ra kết quả khác nhau dù cùng dữ liệu phiên | Dùng `HashMap`, RNG không gieo hạt cố định, `sort_unstable_by_key`, hoặc gọi `Instant::now()`. | Thay bằng `BTreeMap`, `VirtualClock`, `splitmix64` và sắp xếp hàng đợi bay theo khóa duy nhất `(arrives_at, id)`. |
| **Phơi nhiễm vỡ hoặc ma** | Vị thế vọt qua hạn mức dù `RiskGate` trả `Ok(())` | Không đặt chỗ `in_flight` trong `publish`, hoặc cộng thẳng `quantity` thay vì `rested + filled` sau lệnh bị STP. | Thực hiện đặt chỗ ba tầng tức thời và cập nhật `resting` đúng theo phần còn thực sự treo trên sổ. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa dưới đây tái hiện chính xác cặp lỗi **Borrow Checker** kinh điển khi viết bộ khớp lệnh `LitVenue` (`E0502`) và bộ điều phối `Ecosystem` (`E0499`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Borrow Checker: E0502 & E0499):
use std::collections::BTreeMap;

struct LitBook {
    bids: BTreeMap<i64, i64>,
    our_orders: BTreeMap<u64, (i64, i64)>,
}

impl LitBook {
    fn reduce_bid(&mut self, price: i64, qty: i64) {
        if let Some(v) = self.bids.get_mut(&price) {
            *v -= qty;
        }
    }
    fn purge_all_ours(&mut self) {
        for (&id, &(price, qty)) in self.our_orders.iter() {
            self.reduce_bid(price, qty);
            let _ = id;
        }
    }
}

struct MiniEco {
    lit: LitBook,
    pos: i64,
}

impl MiniEco {
    fn lit_mut(&mut self) -> &mut LitBook { &mut self.lit }
    fn pos_mut(&mut self) -> &mut i64 { &mut self.pos }
    fn update_both(&mut self) {
        let l = self.lit_mut();
        let p = self.pos_mut();
        *p += 1;
        l.purge_all_ours();
    }
}

fn main() {
    let mut eco = MiniEco {
        lit: LitBook { bids: BTreeMap::new(), our_orders: BTreeMap::new() },
        pos: 0,
    };
    eco.update_both();
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024 src/main.rs`:

```text
error[E0502]: cannot borrow `*self` as mutable because it is also borrowed as immutable
  --> src/main.rs:16:13
   |
15 |           for (&id, &(price, qty)) in self.our_orders.iter() {
   |           -                           ----------------------
   |           |                           |
   |           |                           immutable borrow occurs here
   |  _________|                           immutable borrow later used here
   | |
16 | |             self.reduce_bid(price, qty);
   | |             ^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
17 | |             let _ = id;
18 | |         }
   | |_________- this for loop borrows `*self` immutably, preventing mutation within its body
   |
   = help: consider using an index-based loop instead, or collecting modifications into a separate collection

error[E0499]: cannot borrow `*self` as mutable more than once at a time
  --> src/main.rs:32:17
   |
31 |         let l = self.lit_mut();
   |                 ---- first mutable borrow occurs here
32 |         let p = self.pos_mut();
   |                 ^^^^ second mutable borrow occurs here
33 |         *p += 1;
34 |         l.purge_all_ours();
   |         - first borrow later used here
```

Hãy quan sát cách `rustc` chỉ rõ nguyên nhân gốc của cả hai lỗi:
- Với **`E0502`**, vòng lặp `self.our_orders.iter()` mượn bất biến toàn bộ `*self` (vì chữ ký `reduce_bid(&mut self, ...)` yêu cầu mượn khả biến toàn bộ `self`, nên trình biên dịch không thể chứng minh `reduce_bid` có đụng vào `self.our_orders` hay không). Cách sửa sạch như `fill_ours_at_level` trong `ch85` là thu thập các cặp `(price, qty)` (hoặc ID) sang một `Vec` rồi kết thúc vòng lặp đọc trước khi đột biến `bids` — tương đương hành động chống *iterator invalidation* ở C++.
- Với **`E0499`**, vì `lit_mut(&mut self)` và `pos_mut(&mut self)` đều là phương thức nhận `&mut self`, ranh giới hàm che mất thông tin về hai trường rời rạc. Chỉ cần đổi sang truy cập trực tiếp hai trường `self.lit.purge_all_ours()` và `self.pos += 1` (hoặc tách `reduce_bid` thành hàm tự do nhận `&mut self.bids`), trình kiểm tra mượn tự động tách trường thành công mà không cần sao chép dữ liệu.

Tương tự, khi thiết kế giao diện đa chiến lược cho `Ecosystem::run`, việc vô tình thêm tham số generic vào phương thức của trait `Strategy` hoặc bỏ quên lớp bọc `Box<dyn ...>` lập tức kích hoạt cặp lỗi **`E0277`** và **`E0038`**:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Trait Resolution & Dyn Compatibility: E0277 & E0038):
trait Strategy {
    fn evaluate<T>(&mut self, snap: &T) -> Vec<i64>;
}

struct Maker;
impl Strategy for Maker {
    fn evaluate<T>(&mut self, _snap: &T) -> Vec<i64> {
        Vec::new()
    }
}

trait CleanStrategy {
    fn name(&self) -> &str;
}

struct StratSlot<T>(T);
fn dispatch_slot(_slot: StratSlot<dyn CleanStrategy>) {}

fn main() {
    let _bad: Vec<Box<dyn Strategy>> = vec![Box::new(Maker)];
    let _ = dispatch_slot;
}
```

Đầu ra chẩn đoán tương ứng từ `rustc --edition 2024`:

```text
error[E0277]: the size for values of type `(dyn CleanStrategy + 'static)` cannot be known at compilation time
  --> src/main.rs:17:25
   |
17 | fn dispatch_slot(_slot: StratSlot<dyn CleanStrategy>) {}
   |                         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ doesn't have a size known at compile-time
   |
   = help: the trait `Sized` is not implemented for `(dyn CleanStrategy + 'static)`
note: required by an implicit `Sized` bound in `StratSlot`
  --> src/main.rs:16:18
   |
16 | struct StratSlot<T>(T);
   |                  ^ required by the implicit `Sized` requirement on this type parameter in `StratSlot`
help: you could relax the implicit `Sized` bound on `T` if it were used through indirection like `&T` or `Box<T>`
  --> src/main.rs:16:18
   |
16 | struct StratSlot<T>(T);
   |                  ^  - ...if indirection were used here: `Box<T>`
   |                  |
   |                  this could be changed to `T: ?Sized`...

error[E0038]: the trait `Strategy` is not dyn compatible
  --> src/main.rs:20:27
   |
20 |     let _bad: Vec<Box<dyn Strategy>> = vec![Box::new(Maker)];
   |                           ^^^^^^^^ `Strategy` is not dyn compatible
   |
note: for a trait to be dyn compatible it needs to allow building a vtable
      for more information, visit <https://doc.rust-lang.org/reference/items/traits.html#dyn-compatibility>
  --> src/main.rs:2:8
   |
 1 | trait Strategy {
   |       -------- this trait is not dyn compatible...
 2 |     fn evaluate<T>(&mut self, snap: &T) -> Vec<i64>;
   |        ^^^^^^^^ ...because method `evaluate` has generic type parameters
   = help: consider moving `evaluate` to another trait
   = help: only type `Maker` implements `Strategy`; consider using it directly instead.
```

Lý do rất rõ ràng: `Box<dyn Strategy>` chỉ dựng được bảng hàm ảo (*vtable*) một kích thước cố định lúc biên dịch khi số lượng phương thức trong trait là hữu hạn và biết trước kiểu tham số cụ thể; một hàm generic như `evaluate<T>` có vô số thể hiện đơn hình hóa tiềm ẩn nên phá vỡ tính tương thích động (`E0038`). Do đó trong `ch85`, `Strategy::evaluate` cố định tham số `&MarketSnapshot` và các chiến lược dị biệt (`ManagedMaker`, `CrossVenueArb`) được lưu gọn trong `&mut [Box<dyn Strategy>]`.

---

## Tóm tắt chương & Bài tập rèn luyện

### 6 điểm cốt lõi cần ghi nhớ

1. **Năm mảnh đúng riêng lẻ vẫn có thể ghép thành một hệ thống sai**: Toàn bộ năm lỗi kinh điển (đoán chiều từ giá, khớp tràn nhiều mức, báo giá treo tự bóp cổ, cổng rủi ro mù lệnh đang bay và nhà tạo lập cắt qua sổ) đều chỉ bộc lộ khi chạy tích hợp đầu–cuối.
2. **Cổng rủi ro phải đặt chỗ theo ba tầng, không chỉ kiểm tra tĩnh**: Nhiều ý định phát ra trong cùng một nhịp đều nhìn thấy cùng một trạng thái sàn chưa kịp cập nhật; phải cộng đủ `position + resting + in_flight` và giữ chỗ ngay lập tức sau mỗi lệnh duyệt trong `publish`.
3. **Không suy luận lại dữ liệu vốn đã có sẵn**: `Fill` bắt buộc phải mang theo `side: Side` tường minh để kế toán `Position` và bộ theo dõi `peak_abs_position` không bao giờ đảo dấu khi thị trường dịch chuyển.
4. **Lệnh hủy phải đi đường ưu tiên và vượt qua `kill_switch_on`**: Nếu lệnh hủy bị chặn bởi công tắc ngắt khẩn cấp hoặc phải xếp hàng trễ cùng lệnh mới, hệ thống không bao giờ rút được rủi ro tồn kho đang treo trên sổ.
5. **Chênh lệch giá hai sàn là phòng vệ theo khối lượng thực khớp (`PlaceHedged`)**: Do bất đối xứng giữa CLOB (có thể hủy hoặc khớp một phần) và AMM (luôn khớp đủ), hệ thống phải chạy chân không chắc trước, sau đó dùng công thức nghịch đảo `input_for_output` phòng vệ chính xác trên bể và ghi sổ ở đúng giá thực nhận trên bể.
6. **Phân biệt tính đúng cơ học với tính hợp lệ kinh tế**: Kết quả lãi/lỗ trên dữ liệu tổng hợp phụ thuộc mạnh vào giả định liên kết giữa hai sàn; thứ đáng tin và có giá trị chuyển giao sang sản xuất là các **bất biến kỹ thuật** được canh gác bởi bộ kiểm thử tự động.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ giám sát Sức khỏe Hệ sinh thái `HealthMonitor`)**:
   Sử dụng `Ecosystem`, `Metrics` và `LitVenue` của crate `ch85`:
   - Định nghĩa `#[derive(Debug, PartialEq)] pub enum HealthAlert { GateBlockingTooMuch { ratio: f64 }, TooAggressive { passive_ratio: f64 }, RestingOrdersBloated { count: usize }, NoFills }`.
   - Định nghĩa `pub struct HealthMonitor { pub block_threshold: f64, pub passive_threshold: f64, pub resting_threshold: usize }` kèm hàm khởi tạo `pub fn typical() -> Self` (`0.5`, `0.5`, `200`).
   - Cài đặt `pub fn check(&self, eco: &Ecosystem) -> Vec<HealthAlert>` phát hiện bốn triệu chứng tích hợp: cổng rủi ro chặn quá ngưỡng khi `intent_count > 100`, nhà tạo lập cắt sổ làm `passive_ratio() < passive_threshold` khi `filled_qty > 0`, số lệnh treo `our_resting_orders().len()` vượt `resting_threshold`, và đã gửi trên `100` lệnh nhưng `fill_count == 0`.
   - Viết `#[test]` và `pub fn main()` kiểm chứng bộ giám sát im lặng trên hệ khỏe mạnh và phát cảnh báo chính xác khi mô phỏng các triệu chứng suy thoái.

2. **Bài tập 2 (Trung bình — Chiến lược Dẫn dắt từ Bể AMM `PoolLeadFollower`)**:
   Sử dụng `Strategy`, `MarketSnapshot`, `Intent`, `Venue`, `Side`, `Quantity` và `Nanos` của crate `ch85`:
   - Định nghĩa `pub struct PoolLeadFollower { pub threshold_bps: f64, pub quantity: Quantity, pub limit: Quantity, pub entered_at: Option<Nanos>, pub max_hold_ns: Nanos }` với `new(threshold_bps, limit)` đặt `quantity = 10` và `max_hold_ns = 50_000_000` (`50 ms`).
   - Cài đặt `impl Strategy for PoolLeadFollower`: khác với `CrossVenueArb`, chiến lược này coi độ lệch `snap.cross_venue_bps()` giữa bể AMM và `lit_mid()` là tín hiệu **dẫn dắt có hướng** trên `Venue::Lit` (bể đắt hơn thì mua `lit_ask`, bể rẻ hơn thì bán `lit_bid`), nhưng vì **không phòng vệ** nên phải tự khóa vị thế trong `[-limit, limit]` và **bắt buộc thoát vị thế** về `0` khi giữ quá `max_hold_ns`.
   - Viết `#[test]` và `pub fn main()` chứng minh chiến lược mở đúng chiều khi vượt ngưỡng, thoát lệnh đúng hạn sau `50 ms`, và tôn trọng hạn mức `gate.max_position` khi chạy toàn phiên trên `Ecosystem`.

3. **Bài tập 3 (Nâng cao — Chiến lược Arbitrage Tính Đúng Giá Hiệu dụng & Phí Bể `NetArbStrategy`)**:
   Sử dụng `Strategy`, `MarketSnapshot`, `ChainVenue`, `Intent`, `Venue`, `Side`, `Quantity` của crate `ch85`:
   - Lưu ý rằng `CrossVenueArb` trong crate gốc chỉ so sánh giá cận biên `snap.chain_price` với `lit_mid()`, bỏ qua phí `30 bps`, nửa độ rộng *spread* (`lit_ask` vs `lit_bid`) và độ cong trượt giá của bể AMM.
   - Định nghĩa `pub struct NetArbStrategy { pub pool_fee_bps: u32, pub min_edge_bps: f64, pub quantity: Quantity, pub deadband_skipped: u64 }`.
   - Trong `evaluate(&mut self, snap: &MarketSnapshot, _position: Quantity) -> Vec<Intent>`, dựng lại trạng thái bể tức thời `ChainVenue::new(snap.chain_reserve_x, snap.chain_reserve_y, self.pool_fee_bps)`:
     - Nếu `raw_bps > 0.0` (chuỗi khối đắt hơn): lấy `ask = snap.lit_ask?`, tính giá bán thực nhận trên bể qua `pool.effective_price(true, qty as u128)` rồi tính biên ròng `net_edge_bps` so với `ask.price`.
     - Nếu `raw_bps <= 0.0` (chuỗi khối rẻ hơn): lấy `bid = snap.lit_bid?`, tính chi phí mua đúng `qty` đơn vị X trên bể qua `pool.input_for_output(false, qty as u128)` rồi tính biên ròng `net_edge_bps` so với `bid.price`.
     - Nếu `net_edge_bps < self.min_edge_bps`, tăng `self.deadband_skipped += 1` và đứng ngoài; ngược lại phát `Intent::PlaceHedged { venue: Venue::Lit, ..., hedge_on: Venue::Chain }`.
   - Viết `#[test]` và `pub fn main()` chứng minh: (1) chênh lệch nhỏ (`+20 bps`) nằm trong vùng chết phí `30 bps` bị lọc bỏ hoàn toàn (`deadband_skipped == 1`), và (2) khi chạy qua `Ecosystem::run`, mọi lệnh khớp đều được phòng vệ giữ `eco.position.quantity == 0`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Ba trong bốn điều kiện cảnh báo dùng **tỉ lệ** (`block_ratio()`, `passive_ratio()`) để ngưỡng phát hiện không phụ thuộc vào độ dài phiên giao dịch hay tổng số sự kiện, còn điều kiện số lệnh treo dùng `.len()` của `eco.venue_lit.our_resting_orders()`. Hãy bảo vệ các ngưỡng tỉ lệ bằng điều kiện tối thiểu (`intent_count > 100`, `filled_qty > 0`, `orders_sent > 100`) để tránh cảnh báo giả ở vài nhịp khởi động đầu phiên.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, PartialEq)]
pub enum HealthAlert {
    GateBlockingTooMuch { ratio: f64 },
    TooAggressive { passive_ratio: f64 },
    RestingOrdersBloated { count: usize },
    NoFills,
}

pub struct HealthMonitor {
    pub block_threshold: f64,
    pub passive_threshold: f64,
    pub resting_threshold: usize,
}

impl HealthMonitor {
    pub fn typical() -> Self {
        HealthMonitor {
            block_threshold: 0.5,
            passive_threshold: 0.5,
            resting_threshold: 200,
        }
    }

    pub fn check(&self, eco: &Ecosystem) -> Vec<HealthAlert> {
        let m = &eco.metrics;
        let mut out = Vec::new();

        // Triệu chứng ③+④: phơi nhiễm kẹt, cổng chặn gần như mọi thứ.
        if m.intent_count > 100 && m.block_ratio() > self.block_threshold {
            out.push(HealthAlert::GateBlockingTooMuch {
                ratio: m.block_ratio(),
            });
        }
        // Triệu chứng ⑤: nhà tạo lập đang cắt qua sổ.
        if m.filled_qty > 0 && m.passive_ratio() < self.passive_threshold {
            out.push(HealthAlert::TooAggressive {
                passive_ratio: m.passive_ratio(),
            });
        }
        // Triệu chứng ③: báo giá không bao giờ được rút.
        let resting = eco.venue_lit.our_resting_orders().len();
        if resting > self.resting_threshold {
            out.push(HealthAlert::RestingOrdersBloated { count: resting });
        }
        if m.orders_sent > 100 && m.fill_count == 0 {
            out.push(HealthAlert::NoFills);
        }
        out
    }
}

#[test]
fn exercise_1_health_monitor_detects_all_failure_modes() {
    let mut eco = Ecosystem::new(
        ChainVenue::new(INITIAL_POOL.0, INITIAL_POOL.1, INITIAL_POOL.2),
        LatencyModel::typical(),
        ReplaySpeed::Unbounded,
    );
    let mon = HealthMonitor::typical();
    assert!(mon.check(&eco).is_empty());

    // Mô phỏng kịch bản tự bóp cổ + quá chủ động
    eco.metrics.intent_count = 200;
    eco.metrics.orders_blocked = 180;
    eco.metrics.filled_qty = 100;
    eco.metrics.aggressive_qty = 80;
    let alerts = mon.check(&eco);
    assert!(alerts.iter().any(|a| matches!(a, HealthAlert::GateBlockingTooMuch { .. })));
    assert!(alerts.iter().any(|a| matches!(a, HealthAlert::TooAggressive { .. })));
}

pub fn main() {
    let session = generate_session(5_000, 0xCAFE, 10_000);
    let mut eco = Ecosystem::new(
        ChainVenue::new(INITIAL_POOL.0, INITIAL_POOL.1, INITIAL_POOL.2),
        LatencyModel::typical(),
        ReplaySpeed::Unbounded,
    );
    let mut strats: Vec<Box<dyn Strategy>> = vec![Box::new(ManagedMaker::new(200))];
    eco.run(&session, &mut strats);
    let alerts = HealthMonitor::typical().check(&eco);
    println!("Bài tập 1 hoàn tất: cảnh báo trên hệ khỏe = {:?}", alerts);
    assert!(alerts.is_empty());
}
```

Điểm quan trọng: ba trong bốn cảnh báo dựa trên **tỉ lệ**, không phải số tuyệt đối (cảnh báo số lệnh treo là ngưỡng tuyệt đối nên phải chỉnh theo quy mô chiến lược). Số tuyệt đối phụ thuộc độ dài phiên; tỉ lệ mới so sánh được giữa các ngày giao dịch khác nhau và dùng để đặt ngưỡng cảnh báo trong sản xuất.
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Ưu tiên kiểm tra điều kiện **thoát vì hết thời gian giữ** (`snap.timestamp.saturating_sub(t0) > self.max_hold_ns && position != 0`) ngay đầu hàm `evaluate` trước khi tìm tín hiệu vào mới, đặt lại `self.entered_at = None` và phát lệnh đóng ngược chiều khớp với khối lượng tối đa `position.abs().min(m.quantity)`. Sau đó mới kiểm tra `snap.cross_venue_bps()` và giới hạn tồn kho `self.limit` để mở vị thế mới.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct PoolLeadFollower {
    pub threshold_bps: f64,
    pub quantity: Quantity,
    pub limit: Quantity,
    /// Thời điểm vào lệnh gần nhất — nền của giới hạn thời gian giữ.
    pub entered_at: Option<Nanos>,
    pub max_hold_ns: Nanos,
}

impl PoolLeadFollower {
    pub fn new(threshold_bps: f64, limit: Quantity) -> Self {
        PoolLeadFollower {
            threshold_bps,
            quantity: 10,
            limit,
            entered_at: None,
            max_hold_ns: 50_000_000, // 50 ms
        }
    }
}

impl Strategy for PoolLeadFollower {
    fn name(&self) -> &str {
        "pool_lead_follower"
    }

    fn evaluate(&mut self, snap: &MarketSnapshot, position: Quantity) -> Vec<Intent> {
        // Hết thời gian giữ → thoát, bất kể lãi hay lỗ. Một cược có hướng
        // không có giới hạn thời gian sẽ biến thành khoản đầu tư dài hạn
        // ngoài ý muốn.
        if let Some(t0) = self.entered_at
            && snap.timestamp.saturating_sub(t0) > self.max_hold_ns
            && position != 0
        {
            self.entered_at = None;
            let (side, level) = if position > 0 {
                (Side::Sell, snap.lit_bid)
            } else {
                (Side::Buy, snap.lit_ask)
            };
            if let Some(m) = level {
                return vec![Intent::Place {
                    venue: Venue::Lit,
                    side,
                    price: m.price,
                    quantity: position.abs().min(m.quantity),
                }];
            }
        }

        let Some(gap) = snap.cross_venue_bps() else {
            return Vec::new();
        };
        if gap.abs() < self.threshold_bps {
            return Vec::new();
        }

        // Bể đắt hơn → dự báo sàn truyền thống sẽ đi LÊN → mua.
        let (side, level) = if gap > 0.0 {
            (Side::Buy, snap.lit_ask)
        } else {
            (Side::Sell, snap.lit_bid)
        };
        if (side == Side::Buy && position >= self.limit)
            || (side == Side::Sell && position <= -self.limit)
        {
            return Vec::new();
        }
        match level {
            Some(m) => {
                self.entered_at = Some(snap.timestamp);
                vec![Intent::Place {
                    venue: Venue::Lit,
                    side,
                    price: m.price,
                    quantity: self.quantity.min(m.quantity),
                }]
            }
            None => Vec::new(),
        }
    }
}

#[test]
fn exercise_2_pool_lead_follower_enters_and_time_exits() {
    let mut strat = PoolLeadFollower::new(100.0, 30);
    let snap_buy = MarketSnapshot {
        timestamp: 10_000_000,
        lit_bid: Some(PriceLevel { price: 9_990, quantity: 50 }),
        lit_ask: Some(PriceLevel { price: 10_000, quantity: 50 }),
        lit_micro_price: Some(9_995.0),
        lit_imbalance: Some(0.0),
        chain_price: 10_200.0, // > +200 bps so với lit_mid
        chain_reserve_x: 1_000,
        chain_reserve_y: 10_200_000,
    };
    let intents = strat.evaluate(&snap_buy, 0);
    assert_eq!(intents.len(), 1);
    assert!(matches!(intents[0], Intent::Place { side: Side::Buy, .. }));

    // Quá 50 ms sau → bắt buộc đóng vị thế dù chênh lệch giá vẫn còn
    let snap_timeout = MarketSnapshot { timestamp: 70_000_000, ..snap_buy };
    let exits = strat.evaluate(&snap_timeout, 10);
    assert_eq!(exits.len(), 1);
    assert!(matches!(exits[0], Intent::Place { side: Side::Sell, quantity: 10, .. }));
}

pub fn main() {
    let session = generate_session(8_000, 0x7777, 10_000);
    let mut eco = Ecosystem::new(
        ChainVenue::new(INITIAL_POOL.0, INITIAL_POOL.1, INITIAL_POOL.2),
        LatencyModel::typical(),
        ReplaySpeed::Unbounded,
    );
    let mut strats: Vec<Box<dyn Strategy>> = vec![Box::new(PoolLeadFollower::new(20.0, 100))];
    eco.run(&session, &mut strats);
    assert!(eco.metrics.orders_sent > 0);
    assert!(eco.metrics.peak_abs_position <= eco.gate.max_position);
    println!(
        "Bài tập 2 hoàn tất: gửi {} lệnh, peak |pos| = {}",
        eco.metrics.orders_sent, eco.metrics.peak_abs_position
    );
}
```

Khác biệt then chốt so với `CrossVenueArb`: chiến lược này **không phòng vệ**, nên nó mang rủi ro định hướng thật sự. Bù lại nó phải tự áp đặt hạn mức vị thế và giới hạn thời gian giữ để tránh biến giao dịch ngắn hạn thành khoản lỗ kẹt dài hạn.
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Hãy dựng bản sao `ChainVenue` ngay trong `evaluate` từ cặp dự trữ `snap.chain_reserve_x`, `snap.chain_reserve_y` và `self.pool_fee_bps`. Ở chiều mua trên `Lit` + bán trên `Chain` (`raw_bps > 0.0`), mức giá bán thực nhận trên bể cho khối lượng `qty` là `pool.effective_price(true, qty as u128)?`; ở chiều ngược lại, mức giá mua `qty` X trên bể là `pool.input_for_output(false, qty as u128)? as f64 / qty as f64`. Đem hai mức giá thực tế này so với `ask.price` hoặc `bid.price` (thay vì `lit_mid()`) để loại bỏ toàn bộ cơ hội ảo nằm trong vùng chết phí + spread.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct NetArbStrategy {
    pub pool_fee_bps: u32,
    pub min_edge_bps: f64,
    pub quantity: Quantity,
    pub deadband_skipped: u64,
}

impl NetArbStrategy {
    pub fn new(pool_fee_bps: u32, min_edge_bps: f64, quantity: Quantity) -> Self {
        NetArbStrategy {
            pool_fee_bps,
            min_edge_bps,
            quantity,
            deadband_skipped: 0,
        }
    }
}

impl Strategy for NetArbStrategy {
    fn name(&self) -> &str {
        "net_arb_strategy"
    }

    fn evaluate(&mut self, snap: &MarketSnapshot, _position: Quantity) -> Vec<Intent> {
        let pool = ChainVenue::new(snap.chain_reserve_x, snap.chain_reserve_y, self.pool_fee_bps);
        let Some(raw_bps) = snap.cross_venue_bps() else {
            return Vec::new();
        };

        if raw_bps > 0.0 {
            // Chuỗi khối đắt hơn -> mua chân Lit (best_ask), bán phòng vệ trên Chain
            let Some(ask) = snap.lit_ask else { return Vec::new() };
            let qty = self.quantity.min(ask.quantity);
            if qty <= 0 {
                return Vec::new();
            }
            let Some(chain_sell_px) = pool.effective_price(true, qty as u128) else {
                return Vec::new();
            };
            let net_edge_bps = (chain_sell_px - ask.price as f64) / ask.price as f64 * 10_000.0;
            if net_edge_bps < self.min_edge_bps {
                self.deadband_skipped += 1;
                return Vec::new();
            }
            vec![Intent::PlaceHedged {
                venue: Venue::Lit,
                side: Side::Buy,
                price: ask.price,
                quantity: qty,
                hedge_on: Venue::Chain,
            }]
        } else {
            // Chuỗi khối rẻ hơn -> bán chân Lit (best_bid), mua phòng vệ trên Chain
            let Some(bid) = snap.lit_bid else { return Vec::new() };
            let qty = self.quantity.min(bid.quantity);
            if qty <= 0 {
                return Vec::new();
            }
            let Some(y_in) = pool.input_for_output(false, qty as u128) else {
                return Vec::new();
            };
            let chain_buy_px = y_in as f64 / qty as f64;
            let net_edge_bps = (bid.price as f64 - chain_buy_px) / bid.price as f64 * 10_000.0;
            if net_edge_bps < self.min_edge_bps {
                self.deadband_skipped += 1;
                return Vec::new();
            }
            vec![Intent::PlaceHedged {
                venue: Venue::Lit,
                side: Side::Sell,
                price: bid.price,
                quantity: qty,
                hedge_on: Venue::Chain,
            }]
        }
    }
}

#[test]
fn exercise_3_net_arb_filters_fee_deadband_and_stays_flat() {
    // 1. Lệch nhỏ 20 bps (< phí bể 30 bps + nửa spread): bị lọc bỏ dù cross_venue_bps > 0
    let mut strat = NetArbStrategy::new(30, 10.0, 10);
    let deadband_snap = MarketSnapshot {
        timestamp: 1,
        lit_bid: Some(PriceLevel { price: 9_995, quantity: 50 }),
        lit_ask: Some(PriceLevel { price: 10_005, quantity: 50 }),
        lit_micro_price: Some(10_000.0),
        lit_imbalance: Some(0.0),
        chain_price: 10_020.0, // +20 bps so với lit_mid, nhưng bán trên bể chịu phí 30 bps (~9_990 < ask 10_005)!
        chain_reserve_x: 2_000_000,
        chain_reserve_y: 20_040_000_000,
    };
    assert!(strat.evaluate(&deadband_snap, 0).is_empty());
    assert_eq!(strat.deadband_skipped, 1);

    // 2. Chạy toàn phiên với ngưỡng dương -> phát PlaceHedged và vị thế ròng về đúng 0
    let session = generate_session(8_000, 0x7777, 10_000);
    let mut eco = Ecosystem::new(
        ChainVenue::new(INITIAL_POOL.0, INITIAL_POOL.1, INITIAL_POOL.2),
        LatencyModel::typical(),
        ReplaySpeed::Unbounded,
    );
    let mut strats: Vec<Box<dyn Strategy>> = vec![Box::new(NetArbStrategy::new(30, 10.0, 10))];
    eco.run(&session, &mut strats);
    assert!(eco.hedge_count > 0);
    assert_eq!(eco.position.quantity, 0);
}

pub fn main() {
    let session = generate_session(8_000, 0x7777, 10_000);
    let mut eco = Ecosystem::new(
        ChainVenue::new(INITIAL_POOL.0, INITIAL_POOL.1, INITIAL_POOL.2),
        LatencyModel::typical(),
        ReplaySpeed::Unbounded,
    );
    let mut strats: Vec<Box<dyn Strategy>> = vec![Box::new(NetArbStrategy::new(30, 10.0, 10))];
    eco.run(&session, &mut strats);
    assert_eq!(eco.position.quantity, 0);
    println!(
        "Bài tập 3 hoàn tất: {} phòng vệ, vị thế ròng = {}, realized_pnl = {:.1}",
        eco.hedge_count, eco.position.quantity, eco.position.realized_pnl
    );
}
```

Chiến lược `NetArbStrategy` nối liền hai phần kiến thức: nó dùng hàm định giá thực tế của AMM ([Chương 78](./chuong_78.md)) để triệt tiêu các tín hiệu lỗ sau phí và trượt giá trước khi phát ý định, rồi ủy thác toàn bộ phần bất đối xứng khớp cho cơ chế phòng vệ `PlaceHedged` của hệ sinh thái tích hợp.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Barry Johnson — *Algorithmic Trading and DMA* (tích hợp Matching Engine, Market Data Feed, Strategy & Pre-Trade RiskGate).
2. Irene Aldridge — *High-Frequency Trading: A Practical Guide to Algorithmic Strategies and Trading Systems*, 2nd ed. (Wiley, 2013).
3. FoundationDB & TigerBeetle Engineering — *Deterministic Simulation Testing (DST) with Virtual Clocks*.
