# Chương 78: Thị trường blockchain — AMM, MEV & Chênh lệch giá CEX–DEX (Blockchain Market Microstructure)

## Giới thiệu & Mục tiêu học tập

Trong suốt bốn chương từ [Chương 74](./chuong_74.md) đến [Chương 77](./chuong_77.md), chúng ta đã xây dựng các cấu kiện cốt lõi của một hệ thống giao dịch tần suất cao (HFT) trên thị trường tài chính truyền thống: đo độ trễ theo phân vị với vòng Disruptor, giải mã dữ liệu nhị phân qua UDP multicast để dựng sổ lệnh L2/L3, phục dựng phiên giao dịch bằng đồng hồ ảo tất định và chặn lệnh hỏng tại cổng rủi ro trước giao dịch. Trên những sàn giao dịch tập trung (**CEX** — *Centralized Exchange*) như Nasdaq, CME hay Binance, mọi lợi thế cạnh tranh xoay quanh **tốc độ vật lý**: lệnh của bạn được gửi qua đường truyền riêng tư tới động cơ khớp lệnh trung tâm, ẩn danh trước các đối thủ cho tới khi đã khớp trên sổ lệnh giới hạn trung tâm (**CLOB** — *Central Limit Order Book* tại [Chương 69](./chuong_69.md)), và hai lệnh đồng giá được phân xử công bằng theo **thứ tự thời gian đến**.

Bước sang thị trường phi tập trung trên blockchain (**DEX** — *Decentralized Exchange*), ba giả định nền tảng đó bị đảo ngược hoàn toàn. Không còn máy chủ khớp lệnh tập trung nào nhận lệnh trong bóng tối, và không còn bảng giá mua–bán đặt theo mức giá rời rạc đòi hỏi hàng triệu thao tác cập nhật trạng thái tốn kém gas mỗi giây. Thay vào đó, giá tài sản được định đoạt bằng một đường cong toán học thuần túy đặt trên hợp đồng thông minh gọi là **Nhà tạo lập thị trường tự động** (**AMM** — *Automated Market Maker*), mọi giao dịch chờ xử lý nằm lộ thiên trong hàng chờ công khai (**mempool**), và thứ tự thực thi trong khối không thuộc về người bấm nút sớm nhất mà thuộc về **người trả phí ưu tiên cao nhất** cho người xây khối. Chính sự thay đổi luật chơi ở tầng vi cấu trúc này biến bài toán giao dịch blockchain từ cuộc đua độ trễ nano-giây thành cuộc chiến **sắp xếp thứ tự giao dịch** và **tối ưu hóa thanh khoản trên đường cong**, đồng thời phơi bày bốn hiện thực kỹ thuật khắc nghiệt đã được chứng minh ngoài thực tế:

1. **Mempool Công khai — "Khu rừng tối" (*Ethereum is a Dark Forest*, 2020) & *Flash Boys 2.0* (2019)**: Trong bài báo học thuật *Flash Boys 2.0* (Daian và cộng sự, 2019), các nhà nghiên cứu lần đầu hệ thống hóa hiện tượng bot chênh lệch giá đấu giá công khai phí gas (*Priority Gas Auction* — PGA) để giành quyền đứng đầu khối trên các sàn DEX đầu tiên, đặt nền móng cho khái niệm **MEV** (*Maximal Extractable Value* — Giá trị moi được tối đa). Không lâu sau, bài viết kinh điển *"Ethereum is a Dark Forest"* (Dan Robinson & Georgios Konstantopoulos, 2020) mô tả chính xác môi trường vận hành của mempool công khai: hàng nghìn bot tìm kiếm tổng quát (*generalized frontrunners*) liên tục đọc từng giao dịch đang chờ xác nhận, giải mã dữ liệu `calldata` ([Chương 73](./chuong_73.md)), mô phỏng trạng thái máy ảo EVM tại chỗ chỉ trong vài mili-giây và sao chép hoặc chen ngang bất kỳ giao dịch sinh lời nào bằng cách trả phí ưu tiên cao hơn trước khi khối được đóng.
2. **Tổn thất Tạm thời (*Impermanent Loss*) & Tổn thất Tái cân bằng (*LVR*, 2022)**: Khi cung cấp thanh khoản vào một bể AMM tích không đổi $x \cdot y = k$ (như Uniswap v2), nhiều người mới mặc định coi mức phí `0,30%` trên mỗi lượt hoán đổi là dòng thu nhập thụ động an toàn. Thế nhưng nghiên cứu *Automated Market Making and Loss-Versus-Rebalancing* (Milionis, Moallemi, Roughgarden & Zhang, 2022) chứng minh về mặt toán học rằng mỗi khi giá tham chiếu trên sàn tập trung dịch chuyển, bảng giá trên AMM tạm thời bị **lỗi thời** (*stale quote*) cho tới khi các bot arbitrage CEX–DEX lao vào mua rẻ hoặc bán đắt để kéo giá bể về lại thị trường. Chính quá trình này làm nhà cung cấp thanh khoản (**LP**) liên tục bán dần tài sản đang tăng giá và gom thêm tài sản đang giảm giá — một dạng **chọn lọc bất lợi** (*adverse selection*, tương đồng với hàng đợi L3 ở [Chương 75](./chuong_75.md)) khiến tổng tài sản trong bể luôn thấp hơn chiến lược chỉ nắm giữ yên tại chỗ (*HODL*) khi giá biến động mạnh mà phí giao dịch không bù đắp nổi.
3. **Bẫy Trượt giá Lỏng & Tấn công Kẹp lệnh (*Sandwich Attack*) qua Gói Nguyên tử**: Khác với lỗ hổng phần mềm, tấn công kẹp lệnh không phá vỡ bất kỳ dòng mã hợp đồng thông minh nào — nó hoạt động hoàn toàn hợp lệ theo luật của giao thức. Khi một người dùng gửi lệnh hoán đổi lớn lên mempool nhưng lại đặt ngưỡng nhận tối thiểu quá lỏng (`5%`, `50%`, thậm chí `0`), người tìm kiếm MEV (*searcher*) nhìn thấy ngay khoảng đệm trượt giá bị bỏ ngỏ đó. Qua hạ tầng tách người đề xuất và người xây khối (**PBS** — *Proposer-Builder Separation* / Flashbots MEV-Boost), họ đóng gói ba giao dịch thành một **gói nguyên tử** (*bundle*): `[1. Front-run cùng chiều đẩy giá xấu đi] → [2. Giao dịch của nạn nhân khớp sát sàn tối thiểu] → [3. Back-run ngược chiều chốt lời]`. Nếu nạn nhân đặt chốt bảo vệ đủ chặt khiến bước 2 bị hoàn tác (*revert*), cả gói không được đưa vào khối và kẻ tấn công không mất vốn; ngược lại, nếu nạn nhân nới lỏng sàn nhận, toàn bộ phần chênh lệch nằm trong vùng dung sai sẽ bị rút sạch.
4. **Hố sâu Gas cố định & Làm tròn Số nguyên trong Arbitrage CEX–DEX**: Thấy giá ETH trên Binance là `2.000 USDC` còn trên Uniswap là `1.900 USDC` không đồng nghĩa với việc càng mua nhiều trên DEX thì lãi càng to. Vì đường cong $x \cdot y = k$ uốn cong theo khối lượng, mua quá ít sẽ bỏ sót lợi nhuận, còn mua quá nhiều sẽ tự đẩy giá biên trên DEX vọt qua `2.000` khiến phần khối lượng thừa bị lỗ ròng. Ngoài ra, công thức đóng giải tích liên tục thường sai lệch vài đơn vị so với thực tế trên chuỗi vì phép chia số nguyên làm tròn xuống và chi phí phí bể `fee_bps`, đòi hỏi bộ tìm kiếm phải tối ưu trực tiếp trên chính hàm thực thi rời rạc và chỉ phát lệnh khi lợi nhuận gộp vượt qua cả phí sàn CEX lẫn phí gas cố định.

Chương này xây dựng toàn bộ mô hình vi cấu trúc thị trường phi tập trung bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, tất định hoàn toàn) trong crate [code/ch78/src/main.rs](./code/ch78/src/main.rs) với bốn tầng tương tác chặt chẽ:

| Thành phần cốt lõi | Nhiệm vụ trong vi cấu trúc thị trường blockchain | Ánh xạ trong [code/ch78/src/main.rs](./code/ch78/src/main.rs) |
|---|---|---|
| **Bể thanh khoản tích không đổi** | Định giá tự động theo dự trữ $(x, y)$, tính trượt giá phi tuyến, giữ bất biến $k$ không giảm và bảo vệ bằng `min_y` | `Quantity`, `Pool`, `SwapError`, `try_swap_*`, `swap_*`, `slippage`, `k` |
| **Tổn thất tạm thời (LP Risk)** | Định lượng chi phí cơ hội của nhà cung cấp thanh khoản so với nắm giữ thụ động theo tỉ lệ biến động giá $r$ | `impermanent_loss` |
| **Mempool & Tấn công kẹp MEV** | Xếp thứ tự khối ổn định theo phí ưu tiên giảm dần, mô phỏng gói kẹp 3 bước và đo hiệu lực phòng vệ `min_amount_out` | `PendingTx`, `order_block`, `SandwichOutcome`, `simulate_sandwich`, `min_amount_out` |
| **Arbitrage CEX–DEX** | Giải bài toán tối ưu lợi nhuận lõm một biến trên hàm hoán đổi rời rạc bằng tìm kiếm tam phân để đưa giá DEX hội tụ về CEX | `ArbOpportunity`, `find_arb` |

Kiến thức của chương kế thừa trực tiếp số học số nguyên lớn không dấu và bẫy tràn số từ [Chương 03](./chuong_03.md), xử lý lỗi nguyên tử bằng `Result` không hoảng loạn từ [Chương 11](./chuong_11.md), tư duy thuật toán tìm kiếm và hàm đơn điệu/lõm từ [Chương 29](./chuong_29.md) và [Chương 60](./chuong_60.md), nền tảng sổ lệnh CLOB từ [Chương 69](./chuong_69.md), kiến thức hợp đồng thông minh và tầng giao dịch Ethereum EIP-1559 từ [Chương 72](./chuong_72.md)–[Chương 73](./chuong_73.md), cùng bộ khung đo lường, sổ lệnh L3, phát lại tất định và quản trị rủi ro chọn lọc bất lợi từ [Chương 74](./chuong_74.md)–[Chương 77](./chuong_77.md). Ở bước kế tiếp, toàn bộ bể AMM của chương này sẽ ghép nối trực tiếp với sổ lệnh truyền thống trong hệ sinh thái HFT hợp nhất ở [Chương 85](./chuong_85.md) (mọi thuật ngữ chuẩn hóa Việt–Anh tra cứu tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập:
- Phân tích cơ chế tích không đổi, trượt giá phi tuyến và tăng trưởng hằng số k.
- Tính toán tổn thất tạm thời và phân biệt chọn lọc bất lợi của người góp vốn.
- Mô phỏng hàng chờ theo phí ưu tiên và giải phẫu tấn công kẹp lệnh ba bước.
- Thiết lập ngưỡng nhận tối thiểu chặt, mempool riêng tư và đấu giá theo lô.
- Giải bài toán arbitrage CEX–DEX một biến bằng tìm kiếm tam phân rời rạc.

---

## Hình tượng hóa đời sống

Để hình dung rành mạch sự khác biệt giữa sàn giao dịch truyền thống và thị trường blockchain trước khi bước vào các phương trình đại số và mã nguồn Rust, hãy đặt cả bốn cơ chế cốt lõi của chương vào bốn hình ảnh trực quan ngoài đời thực: **máy bán hàng tự động vận hành bằng cân đối trọng**, **chủ quầy đổi tiền chịu thiệt khi tỷ giá vọt mạnh**, **hàng chờ công khai nơi bảo vệ bán chỗ theo tiền boa**, và **hai hồ nước thông nhau qua một ống nối dốc**.

```text
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│  1. AMM (x · y = k) = MÁY BÁN HÀNG TỰ ĐỘNG KHÔNG NGƯỜI BÁN, TỰ NÂNG GIÁ KHI HÀNG VƠI           │
│                                                                                                │
│   Kho khởi tạo: 1.000.000 X  ×  2.000.000.000 Y   ⇒   k = 2.000.000.000.000.000                │
│   Giá niêm yết tại chỗ: 1 X = 2.000,00 Y                                                       │
│                                                                                                │
│   Bạn bán 500.000 X lấy Y (đẩy lượng X vào máy tăng thêm 50%!):                                │
│     • Phần nhận được thực tế: 665.331.998 Y  →  Giá trung bình = 1.330,66 Y/X                  │
│     • Trượt giá = 33,47%! Không phải tiền "phí", mà là ĐỘ CONG của mặt phẳng x·y = k.          │
│     • Muốn rút cạn giọt Y cuối cùng? Cần đưa vào ∞ X → Máy KHÔNG BAO GIỜ CẠN THANH KHOẢN!      │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│  2. TỔN THẤT TẠM THỜI = CÁI GIÁ CỦA VIỆC ĐÓNG VAI CÁI MÁY ĐỔI TIỀN THỤ ĐỘNG                    │
│                                                                                                │
│   Bạn bỏ 1 ETH + 2.000 USDC vào bể. Giá ETH ngoài thị trường tăng gấp 4 lần (lên 8.000 USDC):  │
│     • Nếu chỉ GIỮ YÊN (HODL): 1 ETH (8.000) + 2.000 USDC = 10.000 USDC                         │
│     • Nếu GỬI BỂ AMM:        ~0,5 ETH (4.000) + ~4.000 USDC = 8.000 USDC                       │
│     • Chênh lệch so với HODL = -20,00%! Bể đã tự động BÁN DẦN ETH giá rẻ cho arbitrageur.      │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│  3. MEMPOOL CÔNG KHAI & KẸP LỆNH = ĐỌC TO ĐƠN ĐỔI TIỀN TRƯỚC ĐÁM ĐÔNG CÓ THỂ MUA CHỖ XẾP HÀNG  │
│                                                                                                │
│   Bạn hô lớn giữa sảnh: "Tôi bán 50.000 X lấy ít nhất 47.482.973 Y (cho phép trượt 50%)!"      │
│   Kẻ săn MEV nghe thấy, trả tiền boa cao hơn để bảo vệ xếp thành GÓI 3 BƯỚC trong 1 khối:      │
│     [1. Front-run]  Bot bán trước 200.000 X → giá Y/X tụt từ 2.000 xuống 1.389,58              │
│     [2. Nạn nhân]   Bạn bán 50.000 X ở giá xấu → chỉ nhận 66.507.897 Y (mất 28.458.050 Y!)     │
│     [3. Back-run]   Bot dùng Y vừa gom mua lại X ở giá đáy → thu hồi 214.426 X (LÃI 14.426 X!) │
│   Phòng vệ cứng duy nhất: hạ ngưỡng tối thiểu lên 94.491.117 Y (0,5%) → Bước 2 TỪ CHỐI KHỚP!   │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│  4. CHÊNH LỆCH GIÁ CEX–DEX = TỐI ƯU LƯỢNG BƠM NƯỚC GIỮA HAI BỂ CÓ MA SÁT ĐƯỜNG ỐNG             │
│                                                                                                │
│   Binance: 1 X = 2.000,00 Y   │   Uniswap: 1 X = 1.900,00 Y  (DEX đang rẻ hơn 5,26%)           │
│   Bơm ít quá → bỏ lại tiền trên bàn.   Bơm nhiều quá → tự đẩy giá DEX vượt quá 2.000,00!       │
│   Điểm dừng tối ưu: 46.505.857 Y → lãi 1.138.143 Y → kéo giá DEX lên 1.994,01 (cách 0,3% phí)  │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn hình ảnh trên gom trọn một nguyên lý thống nhất: **trên thị trường blockchain, mọi quy tắc phân phối tài nguyên và sắp xếp quyền ưu tiên đều minh bạch bằng toán học ngay từ đầu**. Không có bí mật phòng kín nào giấu sau công thức `x · y = k` hay hàng đợi sắp xếp theo `priority_fee`; ai tính toán chính xác hơn biến thiên của đường cong, độ lệch làm tròn số nguyên và ranh giới dung sai trượt giá sẽ kiểm soát hoàn toàn dòng giá trị chạy qua khối.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Bể Thanh khoản Tích Không Đổi (`x·y = k`), Trượt giá Phi tuyến & Số học Nguyên `u128`

Trong một sổ lệnh giới hạn truyền thống như `L2Book` và `L3Book` của [Chương 75](./chuong_75.md), sàn giao dịch phải duy trì hàng nghìn mức giá rời rạc kèm hàng đợi lệnh cho từng cặp tài sản. Thiết kế đó chạy rất tốt trong RAM máy chủ tập trung với độ trễ vài chục nanosecond, nhưng lại hoàn toàn bất khả thi trên chuỗi khối công khai như Ethereum (EVM), nơi mỗi phép ghi vào bộ nhớ lưu trữ bền vững (`SSTORE`) tiêu tốn hàng nghìn đơn vị gas và dung lượng khối bị giới hạn nghiêm ngặt.

**Nhà tạo lập thị trường tự động tích không đổi** (*Constant Product Market Maker* — CPMM, mô hình lõi của Uniswap v2) giải quyết nút thắt trạng thái này bằng cách thay toàn bộ sổ lệnh bằng **đúng hai biến dự trữ nguyên** $(x, y)$ cùng một hệ số phí `fee_bps` tính theo phần vạn (*basis points*: $1\text{ bps} = 0{,}01\%$, nên `30 bps = 0,30%`). Trạng thái của bể tuân theo đường cong hyperbol tích không đổi:

$$x \cdot y = k$$

Trước bất kỳ giao dịch nào, **giá giao ngay niêm yết** (*spot price*) của tài sản $X$ tính theo tài sản $Y$ là tỷ lệ giữa hai dự trữ $P_X = \frac{y}{x}$. Thế nhưng bạn chỉ mua được một lượng vô cùng nhỏ $\mathrm{d}x \to 0$ ở đúng mức giá tức thời đó. Ngay khi bạn đưa vào một lượng hữu hạn $\Delta x > 0$ để đổi lấy $\Delta y$ ra khỏi bể, hệ thống buộc tích mới của bể sau khi khấu trừ phí giao dịch không được nhỏ hơn $k$ ban đầu.

Cụ thể, giả sử người dùng gửi vào $\Delta x$ đơn vị $X$. Một phần phí tỉ lệ $f = \frac{\text{fee\_bps}}{10\,000}$ được giữ lại làm phần thưởng cho nhà cung cấp thanh khoản, nên lượng đầu vào thực sự tham gia định giá trên đường cong là $\Delta x_{\text{eff}} = \Delta x \cdot (1 - f)$. Để tránh chia phân số bằng dấu phẩy động (`f64`), hợp đồng thông minh thực tế và crate `ch78` nhân đồng thời cả tử số lẫn mẫu số với hằng số `10_000`:

$$\Delta x' = \Delta x \cdot (10\,000 - \text{fee\_bps})$$

Điều kiện bảo toàn bất biến sau khi nhận $\Delta x'$ và xuất $\Delta y$ là:

$$(x \cdot 10\,000 + \Delta x') \cdot (y - \Delta y) \ge x \cdot y \cdot 10\,000$$

Khai triển biểu thức trên để rút $\Delta y$:

$$x \cdot y \cdot 10\,000 - x \cdot 10\,000 \cdot \Delta y + y \cdot \Delta x' - \Delta x' \cdot \Delta y \ge x \cdot y \cdot 10\,000$$

$$\Delta y \cdot (x \cdot 10\,000 + \Delta x') \le y \cdot \Delta x' \implies \Delta y = \left\lfloor \frac{y \cdot \Delta x'}{x \cdot 10\,000 + \Delta x'} \right\rfloor$$

Công thức số nguyên này chứa đựng ba tính chất nền tảng khiến AMM vận hành an toàn tuyệt đối trên môi trường đối kháng không cần tin cậy:

1. **Làm tròn xuống ($\lfloor \cdot \rfloor$) luôn có lợi cho bể**: Phép chia số nguyên `numerator / denominator` trong Rust tự động cắt bỏ phần dư thập phân. Nếu có một giao thức nào làm tròn *lên* dù chỉ `1` đơn vị nhỏ nhất (`1 wei`), kẻ tấn công có thể viết vòng lặp gọi hàng triệu giao dịch siêu nhỏ để rút dần từng đơn vị tài sản khỏi bể cho tới khi phá vỡ hoàn toàn bất biến $k$.
2. **Hằng số $k$ tăng đơn điệu sau mọi giao dịch có phí**: Khi cập nhật trạng thái bể trong `swap_x_for_y`, toàn bộ lượng đầu vào gốc $\Delta x$ (bao gồm cả phần phí $0{,}30\%$) được cộng vào `reserve_x`, trong khi đầu ra $\Delta y$ lại được tính dựa trên $\Delta x'$ nhỏ hơn (`99,70%`). Hệ quả đại số tất yếu là:
   $$k_{\text{after}} = (x + \Delta x)(y - \Delta y) > (x + \Delta x_{\text{eff}})(y - \Delta y) \ge x \cdot y = k_{\text{before}}$$
   Khoản tăng thêm $k_{\text{after}} - k_{\text{before}}$ chính là phần phí giao dịch tích lũy trực tiếp vào tổng giá trị bể cho mọi LP theo đúng tỉ lệ cổ phần, mà hợp đồng không hề phải tốn gas duyệt qua danh sách hàng nghìn ví LP!
3. **Không bao giờ rút cạn thanh khoản ở đầu vào hữu hạn**: Vì $y \cdot \Delta x' < y \cdot (x \cdot 10\,000 + \Delta x')$ với mọi $x > 0$, thương số nguyên luôn thỏa $\Delta y < y$ (`out < self.reserve_y`). Tuy nhiên, nếu quy mô lệnh quá nhỏ khiến `numerator < denominator`, phép chia nguyên cho `out == 0`, nên `try_swap_x_for_y` trả về `Err(SwapError::InsufficientLiquidity)` để từ chối các giao dịch bụi (*dust swap*) vô nghĩa làm phình `reserve_x` mà không trả lại gì.

Tại sao lại dùng **`u128` cố định** trong Rust thay vì `f64`? Như đã phân tích ở [Chương 03](./chuong_03.md), số thực chuẩn IEEE 754 `f64` chỉ có `53` bit phần định trị (tối đa biểu diễn chính xác số nguyên tới $2^{53} \approx 9 \times 10^{15}$), trong khi một token chuẩn ERC-20 có `18` chữ số thập phân (`1 ETH = 10^18 wei`). Ngay cả một giao dịch nhỏ vài chục token cũng vượt xa ngưỡng chính xác của `f64`, dẫn tới sai số mất `wei` và làm lệch bất biến $k$. Kiểu `u128` của Rust lưu chính xác số nguyên tới $\approx 3{,}4 \times 10^{38}$ — đủ dùng cho bể mô phỏng có dự trữ tới tầm $10^{12}$–$10^{14}$; còn trong sản xuất EVM nơi hai token 18 thập phân nhân với nhau đạt $10^{22} \times 10^{22} = 10^{44}$, các hợp đồng thực tế phải nâng tiếp lên số nguyên `U256` (`256` bit).

Dưới đây là dấu vết bộ nhớ và chuyển trạng thái từng bước của một lệnh hoán đổi thành công so với một lệnh bị hoàn tác do vi phạm ngưỡng trượt giá trên `Pool`:

```text
DẤU VẾT THỰC THI & BỘ NHỚ `Pool::swap_x_for_y` (`code/ch78/src/main.rs`)
───────────────────────────────────────────────────────────────────────────────────────────────
Trạng thái gốc trên Stack (32 byte + padding):
  pool = Pool { reserve_x: 1_000_000, reserve_y: 2_000_000_000, fee_bps: 30 }
  k_before = 1_000_000 * 2_000_000_000 = 2_000_000_000_000_000    |  price_x = 2000.00 Y/X

[PHA 1] Gọi thuần túy không đổi trạng thái: try_swap_x_for_y(x_in = 10_000)
  ├─ Kiểm tra biên: x_in != 0 (OK), reserve_x != 0 && reserve_y != 0 (OK)
  ├─ after_fee   = 10_000 * (10_000 - 30)                  = 99_700_000
  ├─ numerator   = 2_000_000_000 * 99_700_000              = 199_400_000_000_000_000  (< u128::MAX)
  ├─ denominator = 1_000_000 * 10_000 + 99_700_000         = 10_099_700_000
  └─ out         = numerator / denominator                 = 19_743_160 (làm tròn xuống từ .6879)

[PHA 2A] Tình huống AN TOÀN: pool.swap_x_for_y(10_000, min_y = 19_700_000)
  ├─ Kiểm tra: out (19_743_160) >= min_y (19_700_000) → ĐẠT!
  ├─ Ghi dự trữ: reserve_x = 1_010_000,  reserve_y = 1_980_256_840
  └─ k_after = 2_000_059_408_400_000 > k_before (+59_408_400_000 tích lũy phí cho LP!)

[PHA 2B] Tình huống TỪ CHỐI NGUYÊN TỬ: pool.swap_x_for_y(10_000, min_y = 19_800_000)
  ├─ Kiểm tra: out (19_743_160) < min_y (19_800_000) → Trả Err(SlippageTooHigh { received, min })
  └─ BẤT BIẾN NGUYÊN TỬ: `reserve_x` và `reserve_y` KHÔNG HỀ BỊ ĐỤNG TỚI (trạng thái giữ nguyên)!
```

Một chi tiết thiết kế xuất sắc trong đoạn mã trên là sự tách biệt giữa **`try_swap_x_for_y(&self, ...)`** (chỉ mượn bất biến `&self` để mô phỏng thuần túy) và **`swap_x_for_y(&mut self, ...)`** (kiểm tra mọi điều kiện lỗi trước rồi mới ghi đè `reserve_x` và `reserve_y`). Nhờ quy tắc "kiểm tra trước, ghi sau" (tương tự mẫu *Checks-Effects-Interactions* trong hợp đồng thông minh), mọi giao dịch thất bại vì `SlippageTooHigh` không bao giờ để lại trạng thái nửa vời trên bể. Ngoài ra, hãy chú ý cách `try_swap_y_for_x` tái sử dụng toàn bộ công thức của `try_swap_x_for_y` chỉ bằng cách tạo một bản sao `Pool` lật ngược hai dự trữ trên stack (`Copy`, `0` cấp phát heap) — loại bỏ hoàn toàn nguy cơ chép nhầm công thức giữa hai chiều hoán đổi.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm tra hiểu biết về số học nguyên và bất biến đường cong $x \cdot y = k$ qua ba câu hỏi sau:

1. Trong `Pool::try_swap_x_for_y`, nếu một người đưa vào `x_in = 1` vào một bể siêu lệch với `reserve_x = 1_000_000_000` và `reserve_y = 100`, tại sao hàm trả về `Err(SwapError::InsufficientLiquidity)` thay vì `Ok(0)`?
2. Giả sử một bể `Pool::new(1_000_000, 2_000_000_000, 0)` có phí bằng `0` (`fee_bps = 0`). Sau một giao dịch hoán đổi `swap_x_for_y(10_000, 0)`, liệu `k_after` có luôn bằng chính xác `k_before` hay không, và nếu lệch thì lệch về phía nào?
3. Nếu ai đó xây một bể với hai token có 18 chữ số thập phân (`reserve_x = 10^21`, `reserve_y = 10^21`) và thử hoán đổi `x_in = 10^19`, bước nào trong `try_swap_x_for_y` sẽ bị tràn `u128` trước tiên?

- **Phân tích**:
  1. Vì `numerator = 100 * 9_970 = 997_000`, trong khi `denominator = 1_000_000_000 * 10_000 + 9_970 > 10^13`, phép chia nguyên `numerator / denominator` cho `out = 0`. Nếu trả về `Ok(0)`, người dùng sẽ mất `x_in` đưa vào bể mà nhận về `0` đơn vị $Y$ — tức tự biếu tiền cho bể! Chặn `out == 0` bằng `InsufficientLiquidity` bảo vệ người dùng khỏi các giao dịch làm tròn về không.
  2. Không nhất thiết bằng tuyệt đối: `k_after` có thể **lớn hơn một chút** so với `k_before`, nhưng **không bao giờ nhỏ hơn**! Lý do là `out = floor(y * x_in / (x + x_in)) <= y * x_in / (x + x_in)`, nên `(x + x_in) * (y - out) >= (x + x_in) * (y - y * x_in / (x + x_in)) = x * y = k_before`. Nhờ phép chia nguyên làm tròn xuống, ngay cả khi `fee_bps = 0`, sai số làm tròn vẫn chỉ có thể làm $k$ giữ nguyên hoặc nhích lên.
  3. Phép nhân `numerator = self.reserve_y * after_fee` sẽ tràn `u128` đầu tiên! Cụ thể, `after_fee ~ 10^19 * 10^4 = 10^23`, nhân với `reserve_y = 10^21` cho kết quả `10^44`, vượt xa ngưỡng tối đa của `u128` ($\approx 3{,}4 \times 10^{38}$). Đó là lý do các nút đồng thuận và hợp đồng EVM dùng kiểu số nguyên `256` bit (`U256`, tối đa $\approx 1{,}15 \times 10^{77}$) cho mọi phép tính nhân chéo trên bể thanh khoản.
</details>

---

### 2. Tổn thất Tạm thời (*Impermanent Loss*), Thanh khoản Tập trung & Chọn lọc Bất lợi (*LVR*)

Khi một nhà cung cấp thanh khoản (LP) gửi cặp tài sản $(x_0, y_0)$ vào bể AMM ở mức giá ban đầu $P_0 = \frac{y_0}{x_0}$ (sao cho tổng giá trị ban đầu của hai bên bằng nhau: $x_0 P_0 = y_0$ và tổng giá trị là $2 y_0$), hợp đồng thông minh không giữ cố định số lượng token đó trong két sắt. Nó biến số dư của bạn thành cổ phần của một **máy bán hàng tự động thụ động** chạy vĩnh viễn theo $x \cdot y = k$.

Hãy theo dõi chuyện gì xảy ra khi giá thị trường bên ngoài dịch chuyển từ $P_0$ sang $P_1 = r \cdot P_0$ (với $r > 0$ là hệ số biến động giá; ví dụ $r = 2$ nghĩa là giá $X$ tăng gấp đôi, $r = 0{,}5$ nghĩa là giá $X$ giảm một nửa). Ngay khi giá trên CEX thay đổi, bảng giá trên DEX lệch khỏi thị trường. Đội ngũ giao dịch chênh lệch giá lập tức mua tài sản bị định giá thấp hoặc bán tài sản bị định giá cao trên bể cho tới khi giá giao ngay của bể khớp với $P_1$ (bỏ qua độ trễ phí nhỏ):

$$\begin{cases}
x_1 \cdot y_1 = k = x_0 \cdot y_0 \\
\frac{y_1}{x_1} = P_1 = r \cdot \frac{y_0}{x_0}
\end{cases}
\implies
x_1 = \frac{x_0}{\sqrt{r}}, \qquad y_1 = y_0 \sqrt{r}$$

Bây giờ hãy so sánh tổng giá trị danh mục (quy về đồng định giá $Y$) của hai lựa chọn tại thời điểm $P_1$:

- **Chiến lược Chỉ nắm giữ (*HODL*)**: Bạn giữ nguyên số lượng ban đầu $(x_0, y_0)$ trong ví:
  $$V_{\text{hold}}(r) = x_0 P_1 + y_0 = x_0 \left(r \frac{y_0}{x_0}\right) + y_0 = y_0 (1 + r)$$
- **Chiến lược Góp vốn vào bể (*LP*)**: Bạn sở hữu lượng tài sản đã bị tái cân bằng $(x_1, y_1)$:
  $$V_{\text{pool}}(r) = x_1 P_1 + y_1 = \frac{x_0}{\sqrt{r}} \left(r \frac{y_0}{x_0}\right) + y_0 \sqrt{r} = 2 y_0 \sqrt{r}$$

Tỉ lệ chênh lệch tương đối giữa việc làm LP (chưa tính phí thu được) và việc ngồi yên giữ tài sản chính là công thức **Tổn thất Tạm thời** (*Impermanent Loss* — hàm `impermanent_loss(r)` trong `ch78`):

$$\text{IL}(r) = \frac{V_{\text{pool}}(r) - V_{\text{hold}}(r)}{V_{\text{hold}}(r)} = \frac{2\sqrt{r}}{1 + r} - 1$$

Nhờ bất đẳng thức Cauchy (AM–GM) cho hai số dương $1$ và $r$, ta luôn có $\frac{1 + r}{2} \ge \sqrt{r}$, suy ra $\frac{2\sqrt{r}}{1 + r} \le 1$ với mọi $r > 0$. Điều đó chứng minh ba tính chất kinh tế cực kỳ quan trọng:

1. **Không bao giờ dương ($\text{IL}(r) \le 0$)**: Dù giá tài sản tăng vọt hay lao dốc, giá trị phần vốn thuần (chưa tính phí) trong bể **không bao giờ vượt quá** việc chỉ nắm giữ hai tài sản ban đầu. Nó chỉ bằng `0` tại đúng một điểm duy nhất $r = 1$.
2. **Đối xứng tuyệt đối qua phép nghịch đảo ($\text{IL}(r) = \text{IL}(1/r)$)**: Thay $r \mapsto 1/r$ ta thu được $\frac{2\sqrt{1/r}}{1 + 1/r} - 1 = \frac{2\sqrt{r}}{r + 1} - 1 = \text{IL}(r)$. Giá tăng gấp `4` lần ($r = 4$) hay tụt xuống còn `1/4` ($r = 0{,}25$) đều gây ra mức thiệt hại phần trăm y hệt nhau (`-20,00%`)!
3. **Cái tên "Tạm thời" là một bẫy tâm lý nguy hiểm**: Khoản lỗ này chỉ "tạm thời" nếu giá quay ngược về đúng mức $P_0$ ban đầu trước khi bạn rút vốn. Ngay khoảnh khắc bạn rút thanh khoản tại $r \neq 1$, tổn thất đó trở thành **lỗ thực hiện vĩnh viễn**. Hơn thế, dưới góc độ vi cấu trúc thị trường hiện đại (**LVR** — *Loss-Versus-Rebalancing*), ngay cả khi giá có đi vòng lên `4x` rồi quay lại `1x`, trong suốt quãng đường đó LP đã liên tục bị các tay chơi CEX–DEX mua rẻ và bán đắt tại từng bước giá, nên chi phí tái cân bằng tích lũy phụ thuộc vào **phương sai biến động $\sigma^2$** của giá thị trường chứ không chỉ phụ thuộc điểm đầu và điểm cuối!

| Hệ số biến động giá $r$ | Giá đổi chiều ngược $1/r$ | So với nắm giữ ($\text{IL}(r)$) | Ý nghĩa kinh tế đối với LP (bể `fee_bps = 30`) |
|---|---|---|---|
| `1,00x` | `1,00x` | `0,00%` | Giá đứng yên; toàn bộ phí thu được là lãi ròng |
| `1,25x` | `0,80x` | `-0,62%` | Biến động nhẹ, chỉ cần doanh thu phí vượt `0,62%` vốn là hòa vốn |
| `1,50x` | `0,67x` | `-2,02%` | Biến động trung bình thường gặp ở cặp tài sản lớn |
| `2,00x` | `0,50x` | `-5,72%` | Tăng gấp đôi hay giảm nửa đều mất gần `5,72%` giá trị so với HODL |
| `4,00x` | `0,25x` | `-20,00%` | Chi phí cơ hội rất lớn; bể khối lượng thấp gần như chắc chắn lỗ so với HODL |
| `10,00x` | `0,10x` | `-42,50%` | Tăng hoặc giảm 10 lần khiến bể mất tới `42,5%` giá trị so với HODL |

Một mở rộng đáng lưu ý trong thực tế sản xuất là **Thanh khoản Tập trung** (*Concentrated Liquidity* — Uniswap v3). Do đường cong $x \cdot y = k$ truyền thống rải thanh khoản đều từ giá $0$ tới $\infty$, phần lớn vốn nằm chết ở các vùng giá không bao giờ được giao dịch tới. Uniswap v3 cho phép LP dồn toàn bộ vốn vào một dải giá hẹp $[P_a, P_b]$, giúp tăng độ sâu thị trường và doanh thu phí trên mỗi đô-la bỏ ra gấp nhiều lần. Tuy nhiên, đây là con dao hai lưỡi: trong dải $[P_a, P_b]$, đường cong trở nên dốc hơn, đồng nghĩa với việc **tổn thất tạm thời và LVR trên mỗi đơn vị vốn cũng bị khuếch đại tương ứng**; và nếu giá thị trường vượt ra ngoài biên $[P_a, P_b]$, vị thế LP lập tức chuyển hóa `100%` sang tài sản đang mất giá và ngừng sinh phí hoàn toàn.

---

### 3. Mempool Công khai, Đấu giá Thứ tự (`PGA` / `PBS`) & Giải phẫu Tấn công Kẹp (*Sandwich Attack*)

Trên sàn giao dịch chứng khoán hay tiền mã hóa tập trung, khi chiến lược của bạn ở [Chương 77](./chuong_77.md) vượt qua cổng rủi ro và đẩy lệnh vào mạng, lệnh đó đi qua đường hầm mã hóa thẳng tới động cơ khớp lệnh và nằm ẩn trong bộ nhớ riêng của sàn cho tới lúc khớp. Trên các mạng blockchain công khai như Ethereum, quy trình diễn ra hoàn toàn ngược lại:

1. Bạn ký giao dịch EIP-1559 ([Chương 73](./chuong_73.md)) gồm `x_in`, `min_y` và mức tiền boa ưu tiên `priority_fee`, rồi phát tán lên mạng ngang hàng P2P ([Chương 71](./chuong_71.md)).
2. Giao dịch nằm phơi bày công khai trong **mempool** của hàng nghìn nút mạng trong suốt `1` đến `12` giây (thời gian tạo một khối Ethereum hiện hành) trước khi được đưa vào khối.
3. Người đề xuất hoặc người xây khối (**Block Builder**) hoàn toàn có quyền sắp xếp lại thứ tự các giao dịch hợp lệ trong khối theo lợi ích kinh tế — mà ở mô hình tối giản `order_block` chính là **sắp xếp giảm dần theo `priority_fee`**.

```text
MÔ HÌNH SẮP XẾP KHỐI TRUYỀN THỐNG (CLOB) vs BLOCKCHAIN MEMPOOL (`order_block`)
───────────────────────────────────────────────────────────────────────────────────────────────

[SÀN TẬP TRUNG — Ưu tiên Thời gian]
  t = 100 ns: Lệnh A đến trước (phí thường)  ──► Khớp #1
  t = 250 ns: Lệnh B đến sau   (phí cao)     ──► Khớp #2   (Không thể mua suất chen trước A!)

[BLOCKCHAIN — `order_block(mempool)` dùng `sort_by_key(|tx| Reverse(tx.priority_fee))`]
  Mempool đến:  [tx0: "người dùng thường" (fee=2), tx1: "bot chen trước" (fee=500), tx2: "kiên nhẫn" (fee=1)]
  Khối đóng gói:
    Vị trí #1: "bot chen trước"    (priority_fee = 500)  ← Đến SAU nhưng trả boa cao → CHẠY ĐẦU!
    Vị trí #2: "người dùng thường" (priority_fee = 2)
    Vị trí #3: "người kiên nhẫn"   (priority_fee = 1)
  (Khi priority_fee bằng nhau, `driftsort` của Rust giữ nguyên thứ tự tương đối → tất định 100%!)
```

Chính đặc quyền sắp xếp thứ tự theo `priority_fee` (và quyền nhận nguyên **gói giao dịch nguyên tử** trong mô hình *Proposer–Builder Separation*) đẻ ra **Tấn công Kẹp lệnh (*Sandwich Attack*)**. Hãy chú ý thật kỹ **chiều của giao dịch** trong `simulate_sandwich` của `code/ch78/src/main.rs` — đây là điểm nhiều tài liệu hay mô tả ngược chiều:

Giả sử nạn nhân đang muốn thực hiện `swap_x_for_y` (tức **bán `50.000 X` để lấy `Y`** trên một bể `Pool(1_000_000 X, 2_000_000_000 Y, 30)`). Nếu không có ai can thiệp, nạn nhân sẽ nhận được `94.965.947 Y`. Khi một kẻ tìm kiếm MEV thấy giao dịch này trong mempool kèm mức bảo vệ lỏng lẻo (ví dụ cho phép trượt `50%`, tức `min_y = 47.482.973 Y`), kẻ tấn công gói một chuỗi 3 giao dịch liên tiếp bằng `200.000 X` vốn tấn công:

```text
DẤU VẾT TRẠNG THÁI 3 BƯỚC CỦA TẤN CÔNG KẸP (`simulate_sandwich`, `attack_capital = 200_000 X`)
───────────────────────────────────────────────────────────────────────────────────────────────
Trạng thái bể ban đầu:  reserve_x = 1_000_000   |  reserve_y = 2_000_000_000  |  price = 2000.00 Y/X
Nạn nhân dự kiến nếu đi một mình (`clean`): bán 50_000 X nhận 94_965_947 Y

  ┌─ BƯỚC 1: FRONT-RUN (Kẻ tấn công bán CÙNG CHIỀU X → Y với 200_000 X trước nạn nhân)
  │    • `b.swap_x_for_y(200_000, 0)` → kẻ tấn công nhận `front_run_out = 332_499_583 Y`
  │    • Bể chuyển sang: reserve_x = 1_200_000  |  reserve_y = 1_667_500_417  |  price = 1389.58 Y/X
  ▼      (Giá Y/X vừa bị đẩy tụt xuống gần 30,5% trước khi lệnh nạn nhân chạm bể!)

  ┌─ BƯỚC 2: NẠN NHÂN THỰC THI (Bán 50_000 X trên bể đã bị đẩy cạn Y)
  │    • Kết quả ước tính `receive_when_sandwiched` = `66_507_897 Y`
  │    • So sánh chốt bảo vệ `victim.min_y`:
  │        ├─ Nếu trượt 50% (`min_y = 47_482_973`): `66_507_897 >= min_y` → KHỚP! Nạn nhân MẤT 28_458_050 Y!
  │        │  Bể chuyển sang: reserve_x = 1_250_000  |  reserve_y = 1_600_992_520  |  price = 1280.79 Y/X
  │        └─ Nếu trượt 0,5% (`min_y = 94_491_117`): `66_507_897 < min_y` → `blocked_by_guard = true`!
  │           Giao dịch nạn nhân REVERT, toàn bộ gói nguyên tử bị loại bỏ → LÃI KẺ TẤN CÔNG = 0!
  ▼

  ┌─ BƯỚC 3: BACK-RUN (Nếu Bước 2 khớp, kẻ tấn công bán NGƯỢC CHIỀU 332_499_583 Y → X)
  └─   • `b.try_swap_y_for_x(332_499_583)` → thu hồi `recovered = 214_426 X`
       • Lợi nhuận ròng: `attacker_profit = 214_426 - 200_000 = +14_426 X` (đã trả cả 2 vòng phí bể 0,3%!)
```

Tại sao kẻ tấn công thu được lãi ròng `+14.426 X`? Bởi vì ở Bước 1, kẻ tấn công bán $X$ ở vùng giá trung bình cao (`~1.662 Y/X`), đẩy nạn nhân phải bán $X$ ở vùng giá xấu hơn (`~1.330 Y/X`), rồi ngay lập tức ở Bước 3 kẻ tấn công mua lại $X$ từ một bể đã ngập tràn $X$ giá rẻ do chính nạn nhân đổ vào (`~1.550 Y/X` tính cả hai chiều)! Thiệt hại `28.458.050 Y` của nạn nhân một phần trả cho phí bể LP (`0,3%` × `3` giao dịch), phần còn lại chảy thẳng vào túi kẻ tìm kiếm MEV (và chia sẻ cho người xây khối qua `priority_fee` hoặc tiền boa `coinbase.transfer`).

Nhìn vào bảng đối chiếu các cơ chế phòng vệ dưới đây để thấy rõ đâu là **phòng vệ cứng toán học** và đâu chỉ là **lớp giảm nhẹ xác suất**:

| Cơ chế phòng vệ | Nguyên lý hoạt động | Điểm mạnh | Giới hạn thực tế / Đánh đổi |
|---|---|---|---|
| **Đặt `min_amount_out` chặt (`0,1%–0,5%`)** | Chặn giao dịch bằng hợp đồng thông minh nếu `out < min_y` | **Đảm bảo toán học cứng** trên chuỗi: bất kỳ ai kẹp vượt ngưỡng đều bị từ chối | Khi thị trường biến động thật trước lúc đóng khối, lệnh dễ bị *revert* và mất phí gas cơ sở |
| **Mempool riêng tư (*Flashbots Protect*, *MEV Blocker*)** | Gửi giao dịch trực tiếp tới người xây khối tin cậy, không phát lên mạng P2P công khai | Che giấu ý định trước bot săn mempool, tránh bị kẹp lệnh mà vẫn dùng được AMM cũ | Phải đặt niềm tin vào nhà điều hành RPC riêng tư không tự khai thác hoặc rò rỉ dữ liệu |
| **Đấu giá theo lô (*Batch Auction* — CoW Swap)** | Gom nhiều lệnh trong một cửa sổ thời gian và khớp ở **cùng một giá thanh toán** (*uniform clearing price*) | Loại bỏ hoàn toàn giá trị của việc chen thứ tự; khớp trực tiếp các lệnh ngược chiều (*CoW*) miễn phí bể | Độ trễ chờ đóng lô (vài chục giây), phụ thuộc hệ sinh thái *solver* cạnh tranh tìm giá tốt |
| **Cam kết – Tiết lộ (*Commit–Reveal*)** | Gửi mã băm ý định ở khối $t$, rồi mới công bố tham số thật ở khối $t+1$ | Kẻ tấn công không đọc được nội dung lệnh trong mempool ở pha cam kết | Tốn 2 giao dịch, tăng độ trễ gấp đôi, và ở pha tiết lộ vẫn cần bảo vệ thời hạn hoặc cấu trúc đấu giá |

Ngoài ra, bài kiểm thử `deeper_pools_are_harder_to_sandwich` trong `code/ch78/src/main.rs` chứng minh một bất biến vật lý quan trọng khác: **độ sâu thanh khoản là lớp khiên tự nhiên**. Cùng một lệnh nạn nhân và cùng vốn kẹp, khi tăng dự trữ bể lên `100` lần (bể sâu so với bể nông), phần trăm trượt giá bị ép giảm theo tỉ lệ tương ứng — khiến biên độ lợi nhuận kẹp co rút về dưới mức bù nổi hai lần phí bể `2 × 0,30% = 0,60%` và phí gas.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy của bạn về cơ chế sắp xếp khối và tấn công kẹp qua ba câu hỏi sau:

1. Tại sao trong `simulate_sandwich`, khi nạn nhân gọi `swap_x_for_y` (đưa $X$ vào lấy $Y$), kẻ tấn công lại front-run bằng `swap_x_for_y` (cùng chiều với nạn nhân) rồi back-run bằng `swap_y_for_x`, chứ không làm ngược lại?
2. Trong `order_block`, tại sao chúng ta dùng `mempool.sort_by_key(|tx| std::cmp::Reverse(tx.priority_fee))` (sắp xếp **ổn định**) thay vì `sort_unstable_by_key` (thường nhanh hơn một chút)?
3. Khi `victim.min_y` chặt tới mức `receive_when_sandwiched < victim.min_y` (`blocked_by_guard = true`), vì sao hàm `simulate_sandwich` gán `attacker_profit = 0` thay vì tính số lỗ phí của kẻ tấn công khi mua rồi tự bán lại?

- **Phân tích**:
  1. Kẻ tấn công cần **làm xấu đi tỷ giá mà nạn nhân sắp nhận** rồi hưởng lợi từ sự đẩy giá tiếp theo của nạn nhân. Khi nạn nhân bán $X$ lấy $Y$, giá trị biên của $X$ tính theo $Y$ giảm theo lượng $X$ có trong bể. Nếu kẻ tấn công bán $X$ lấy $Y$ **trước**, bể bị rút bớt $Y$ và tăng $X$, khiến nạn nhân nhận được ít $Y$ hơn (và tiếp tục đẩy lượng $X$ trong bể tăng thêm nữa!). Sau đó kẻ tấn công dùng chính số $Y$ vừa lấy ở bước 1 để mua lại $X$ khi $Y$ đã trở nên khan hiếm (đắt hơn so với $X$), thu về nhiều $X$ hơn vốn ban đầu.
  2. Vì `sort_by_key` của thư viện chuẩn Rust dùng thuật toán **driftsort ổn định**, giữ nguyên thứ tự gốc trong `mempool` đối với mọi giao dịch có cùng `priority_fee`. Tính **tất định tuyệt đối** này đảm bảo mọi lần chạy thử nghiệm và phát lại lịch sử khối ([Chương 76](./chuong_76.md)) luôn ra kết quả giống hệt nhau trên mọi kiến trúc CPU, tránh phụ thuộc vào chi tiết chia trục ngẫu nhiên hoặc hoán vị nội bộ của `sort_unstable`.
  3. Trong hạ tầng MEV thực tế (như Flashbots bundles), kẻ tấn công không bao giờ gửi riêng lẻ từng giao dịch lên mempool công khai để tự chịu rủi ro lệnh nạn nhân bị revert; họ gửi cả ba giao dịch `[front-run, victim, back-run]` thành **một gói nguyên tử duy nhất**. Người xây khối mô phỏng toàn bộ gói trước: nếu giao dịch của nạn nhân bị hoàn tác hoặc gói không sinh lời ròng, người xây khối từ chối đưa cả gói vào khối (hoặc gói tự hủy nguyên tử), nên kết quả thực tế cho kẻ tấn công là `profit = 0` thay vì lỗ phí `0,60%` từ vòng lặp tự mua tự bán.
</details>

---

### 4. Chênh lệch giá CEX–DEX, Hàm Lợi nhuận Lõm & Tìm kiếm Tam phân Rời rạc (`find_arb`)

Bất kỳ bể AMM cô lập nào cũng **không có nguồn cấp giá tự thân**. Khi giá ETH trên sàn tập trung tăng từ `1.900` lên `2.000`, bể AMM vẫn đứng yên ở tỉ lệ dự trữ cũ cho tới khi có người gửi giao dịch vào làm thay đổi dự trữ. Đội ngũ giao dịch chênh lệch giá (**Arbitrageurs**) chính là cầu nối đồng bộ giá giữa thế giới CEX và thế giới DEX: họ không làm từ thiện để cân giá giúp cộng đồng, mà họ được trả công bằng chính phần chênh lệch giá sau khi trừ mọi chi phí.

Xét tình huống trong `code/ch78/src/main.rs`: trên DEX có một bể `cheap_dex = Pool(1_000_000 X, 1_900_000_000 Y, 30)` với giá niêm yết $P_{\text{dex}} = 1.900{,}00\text{ Y/X}$, trong khi sàn tập trung đang giao dịch ở $P_{\text{cex}} = 2.000{,}00\text{ Y/X}$ (lệch `5,26%`). Chiến lược là đưa $\Delta y$ đơn vị $Y$ vào DEX để mua $\Delta x(\Delta y)$ đơn vị $X$ giá rẻ, rồi bán toàn bộ $\Delta x(\Delta y)$ đó trên CEX thu về $\Delta x(\Delta y) \cdot P_{\text{cex}}$. Lợi nhuận ròng tính bằng $Y$ (chưa trừ phí cố định CEX và gas) là:

$$\Pi(\Delta y) = P_{\text{cex}} \cdot \Delta x(\Delta y) - \Delta y$$

Thoạt nhìn nhiều người nghĩ có bao nhiêu vốn `max_capital` thì cứ dồn hết bấy nhiêu vào để mua rẻ tối đa. Nhưng hãy xét đạo hàm theo $\Delta y$:

- Ở những đơn vị $\Delta y$ đầu tiên, mỗi `1.900 Y` mua được gần `1 X`, bán trên CEX thu `2.000 Y` $\implies$ **lợi nhuận cận biên dương** ($\Pi'(\Delta y) > 0$).
- Nhưng càng bơm nhiều $\Delta y$ vào bể, lượng $X$ trong bể càng cạn, giá biên $1\text{ X}$ trên DEX tăng dần lên `1.950`, `1.994`, rồi vượt qua `2.000`! Từ điểm vượt ngưỡng $\frac{\mathrm{d}\Delta x}{\mathrm{d}\Delta y} = \frac{1}{P_{\text{cex}}}$, mỗi `1 Y` bỏ thêm vào DEX mua về một lượng $X$ có giá trị trên CEX nhỏ hơn `1 Y` $\implies$ **lợi nhuận cận biên âm** ($\Pi'(\Delta y) < 0$), tức là bạn đang tự ăn mòn phần lãi đã kiếm được!

Vì $\Delta x(\Delta y)$ tăng nhưng với tốc độ giảm dần ($\Delta x''(\Delta y) < 0$), hàm lợi nhuận $\Pi(\Delta y)$ là **hàm lõm chặt (unimodal)** có **đúng một cực đại duy nhất** trên đoạn $[1,\, \text{max\_capital}]$. Đây là điều kiện lý tưởng để áp dụng thuật toán **Tìm kiếm Tam phân Rời rạc** (*Discrete Ternary Search*): ở mỗi vòng lặp trên đoạn tìm kiếm `[lo, hi]`, ta chia đoạn thành ba phần bằng hai điểm kiểm thử `m1 = lo + (hi - lo) / 3` và `m2 = hi - (hi - lo) / 3`:
- Nếu `profit_at(m1) < profit_at(m2)`, cực đại không thể nằm bên trái `m1`, nên ta co đoạn tìm kiếm về `[m1 + 1, hi]`.
- Ngược lại (`profit_at(m1) >= profit_at(m2)`), cực đại không thể nằm bên phải `m2`, nên ta co đoạn về `[lo, m2 - 1]`.

Mỗi bước lặp loại bỏ được $\frac{1}{3}$ không gian tìm kiếm. Với không gian tìm kiếm `500_000_000`, chỉ cần khoảng `55` bước là đoạn `[lo, hi]` co về độ rộng $\le 2$ (và hằng số tối đa `200` bước dư sức thu hẹp toàn bộ dải `u128` cỡ $10^{38}$!). Sau khi vòng lặp thu hẹp xong, `find_arb` quét vét cạn cục bộ dải hẹp `[lo ..= min(hi, lo + 8)]` để hóa giải mọi bậc thang phẳng nhỏ sinh ra bởi phép làm tròn số nguyên `x_out` và chuyển đổi sang `i128`.

```text
DẤU VẾT HỘI TỤ TÌM KIẾM TAM PHÂN `find_arb` (`cheap_dex = (1_000_000, 1_900_000_000, 30)`, `cex = 2000.0`)
───────────────────────────────────────────────────────────────────────────────────────────────
Không gian tìm kiếm ban đầu: lo = 1, hi = 500_000_000   (dex_price_before = 1900.00 Y/X)

  Vòng 1: [1, 500_000_000]
    ├─ m1 = 166_666_667  →  profit = -5_822_667 Y   (Đã bơm quá tay! Giá DEX đẩy vọt qua 2000)
    └─ m2 = 333_333_334  →  profit = -35_589_334 Y  (Lỗ nặng hơn nữa)
    ⇒ Vì profit(m1) >= profit(m2), cực đại nằm bên trái m2 → thu hẹp hi = 333_333_333

  Vòng 2: [1, 333_333_333]
    ├─ m1 = 111_111_111  →  profit =   -927_111 Y
    └─ m2 = 222_222_223  →  profit = -13_362_223 Y  ⇒ thu hẹp hi = 222_222_222

  Vòng 3: [1, 222_222_222]
    ├─ m1 =  74_074_074  →  profit =   +755_926 Y   (ĐÃ VƯỢT ĐIỂM HÒA VỐN!)
    └─ m2 = 148_148_149  →  profit = -3_886_149 Y   ⇒ thu hẹp hi = 148_148_148

  Vòng 4: [1, 148_148_148]
    ├─ m1 =  49_382_716  →  profit = +1_133_284 Y
    └─ m2 =  98_765_433  →  profit =   -221_433 Y   ⇒ thu hẹp hi = 98_765_432
  ...
  Quét tinh chỉnh cuối đoạn [lo..=hi]:
    ✅ Tối ưu: `optimal_quantity = 46_505_857 Y`  |  `estimated_return = +1_138_143 Y`
    ✅ Giá DEX hội tụ: `1900.00` ──► `1994.01 Y/X`  (Dừng cách 2000.00 đúng dải phí 0,30%!)
```

Tại sao giá DEX sau arbitrage dừng lại ở **`1994,01 Y/X`** chứ không chạm chính xác `2000,00 Y/X`? Vì bể thu phí `30 bps` (`0,30%`)! Để mua `1 X` từ bể và bán ra `2.000 Y` trên CEX mà vẫn hòa vốn biên sau phí bể, giá giao ngay trên bể tối đa chỉ có thể kéo tới:

$$P_{\text{stop}} = P_{\text{cex}} \cdot (1 - f) = 2.000 \times (1 - 0{,}003) = 1.994{,}00\text{ Y/X}$$

Khoảng giá $[P_{\text{cex}}(1 - f),\, \frac{P_{\text{cex}}}{1 - f}] = [1.994{,}00,\, 2.006{,}02]$ được gọi là **vùng không thể arbitrage** (*no-arbitrage band*). Bất kỳ chênh lệch giá nào nằm lọt trong dải này đều không đủ trả nổi mức phí `0,30%` của bể (chưa kể tới phí gas cố định của blockchain và phí *taker* trên CEX). Điều này cũng lý giải vì sao các bể có phí thấp hơn (như `0,05%` trên Uniswap v3 cho cặp ETH/USDC) bám sát giá CEX chặt hơn nhiều so với bể `0,30%` hay `1,00%` — đồng thời khiến LP ở bậc phí thấp gánh chịu tần suất tái cân bằng LVR cao hơn nếu khối lượng giao dịch không tương xứng.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm tra khả năng đọc sâu thuật toán tối ưu hóa `find_arb` qua ba câu hỏi sau:

1. Tại sao `find_arb` chạy tìm kiếm tam phân trực tiếp trên hàm `pool.try_swap_y_for_x(y_in)` thay vì giải phương trình đạo hàm bậc hai $y_{\text{opt}} = \frac{\sqrt{k \cdot P_{\text{cex}} \cdot (1 - f)} - y}{1 - f}$ bằng `f64`?
2. Khi chạy trên một sàn DEX có **biểu phí bậc thang** (ví dụ: lệnh dưới `10M` chịu `30 bps`, trên `10M` giảm xuống `10 bps`) hoặc tích hợp **hoàn gas cố định** khi vượt ngưỡng khối lượng, giả định nào của tìm kiếm tam phân bị phá vỡ?
3. Ở cuối hàm `find_arb`, vòng lặp tam phân dừng khi `hi <= lo + 2`, nhưng tác giả lại viết `while v <= hi && v <= lo + 8`. Vì sao không lấy thẳng `lo` ngay lập tức?

- **Phân tích**:
  1. Công thức giải tích giả định số thực liên tục vô hạn và bỏ qua bước làm tròn nguyên `floor(numerator / denominator)` lẫn ngưỡng ép kiểu `(x_out as f64 * cex_price) as i128`. Gần đỉnh cực đại nơi độ dốc $\Pi'(\Delta y) \approx 0$, sai số làm tròn của phép chia `u128` và chuyển đổi kiểu có thể khiến giá trị giải tích lệch vài đơn vị so với giá trị cho lợi nhuận thực tế cao nhất trên chuỗi. Tối ưu trực tiếp trên chính hàm thực thi đảm bảo `optimal_quantity` khớp `100%` với kết quả khi giao dịch chạy thật.
  2. Biểu phí bậc thang hoặc ngưỡng nhảy bậc tạo ra **điểm gián đoạn tăng đột ngột** trên hàm lợi nhuận, làm xuất hiện **nhiều cực đại địa phương** (mất tính đơn đỉnh / tính lõm *unimodality*). Khi hàm có hai đỉnh, phép so sánh `profit(m1) < profit(m2)` có thể chặt nhầm mất nửa chứa đỉnh cao nhất toàn cục! Trong trường hợp đó, kỹ sư phải quét lưới thô toàn miền trước khi tinh chỉnh cục bộ quanh từng vùng ứng viên.
  3. Khi khoảng `[lo, hi]` co xuống còn 2 hoặc 3 điểm nguyên (`hi == lo + 2`), phép làm tròn số nguyên có thể tạo ra một đoạn bằng phẳng nhỏ mà ba lần đánh giá tam phân chưa tách bạch hết cực đại rời rạc cuối cùng. Vòng quét vét cạn vài điểm cuối (chặn an toàn ở `lo + 8`) đảm bảo chọn được đúng số nguyên có giá trị `profit_at(v)` lớn nhất trong cả khoảng dư, đồng thời chi phí chỉ tối đa vài lần gọi `try_swap_y_for_x`.
</details>

---

### 5. Bảng Đối Chiếu Liên Ngôn Ngữ (`C / C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Khi xây dựng hạ tầng định tuyến DEX, mô phỏng mempool MEV và bot arbitrage CEX–DEX chạy song song với sổ lệnh truyền thống, bốn hệ sinh thái ngôn ngữ công nghiệp có những đánh đổi thiết kế hoàn toàn khác nhau:

| Khía cạnh kỹ thuật | `C / C++` (C++20 / Động cơ tìm kiếm MEV tốc độ cao) | `Python` (Nghiên cứu DeFi / `web3.py` / Brownie) | `Go` (Nút mạng Geth / Builder Relay) | `Rust 2024` (`ch78`, `alloy`, `revm`, `reth`) |
|---|---|---|---|---|
| **Số học Dự trữ & Tràn số** | Kiểu `uint64_t` không đủ cho `10^18`; `__int128` là phần mở rộng phi chuẩn của GCC/Clang, tràn số có dấu là *Undefined Behavior*. | Kiểu `int` độ chính xác vô hạn tiện thử nghiệm toán học, không bao giờ tràn nhưng chậm gấp hàng chục lần trong vòng lặp tìm kiếm. | `uint64` quá nhỏ; phải cấp phát `math/big.Int` trên heap cho từng phép nhân-chia trung gian gây áp lực lớn lên bộ dọn rác. | Kiểu nguyên thủy `u128`/`i128` chuẩn hóa trên mọi nền tảng (không cấp phát heap), kèm `checked_mul` và chuyển mượt sang `U256` cố định trên stack. |
| **Tính Tất định khi Sắp xếp Khối** | `std::sort` (Introsort) là thuật toán **không ổn định** — muốn giữ thứ tự tương đối khi bằng phí phải đổi sang `std::stable_sort`. | `list.sort()` dùng Timsort ổn định, nhưng vòng lặp thuần Python đánh giá hàng nghìn gói mô phỏng quá chậm cho khung thời gian cạnh tranh `12 s` / khối. | `sort.Slice` mặc định **không ổn định** (phải dùng `sort.SliceStable`), đồng thời duyệt `map` của Go bị ngẫu nhiên hóa thứ tự. | `sort_by_key` dùng **driftsort ổn định**, kết hợp `BTreeMap` tất định, bảo đảm mô phỏng khối và phát lại phiên khớp từng bit. |
| **Xử lý Lỗi Trượt giá Nguyên tử** | Thường trả mã lỗi `int` hoặc ném ngoại lệ; nếu đột biến dự trữ trước khi kiểm tra dễ làm sai trạng thái bể mô phỏng. | Dùng `try/except`, chi phí tung bắt ngoại lệ lớn và dễ sót kiểm tra kiểu lúc viết kịch bản nhanh. | Trả cặp `(uint64, error)`; thiếu `enum` tổng đại số có dữ liệu gắn kèm như `SlippageTooHigh { received, min }`. | Kiểu `Result<Quantity, SwapError>` buộc caller xử lý tường minh mọi lỗi biên; kết hợp `&self` (`try_swap`) trước `&mut self` (`swap`) giúp trạng thái luôn nguyên tử. |
| **Tốc độ Đường nóng Searcher** | Rất nhanh ngang mã máy, nhưng lỗi con trỏ hay rò rỉ bộ nhớ trong lúc mô phỏng đa luồng hàng nghìn đồ thị bể dễ làm sập bot. | Quá chậm cho cuộc đua tìm kiếm đa đường (*multi-hop routing*) thời gian thực giữa hàng trăm bể. | Đủ nhanh cho dịch vụ RPC và relay, nhưng gai dừng của GC (`stop-the-world` / quét heap lớn) làm mất lợi thế trong các cuộc đua micro-giây. | Tốc độ ngang C++ không GC, mô phỏng hàng triệu hoán đổi trên luồng song song mà vẫn giữ `#![forbid(unsafe_code)]`. |
| **Đồng nhất Off-chain & On-chain** | Tách biệt hoàn toàn khỏi ngôn ngữ hợp đồng thông minh (Solidity/Rust). | Chỉ dùng cho script ngoài chuỗi và phân tích sau sự cố. | Phổ biến ở lớp nút mạng thực thi (Geth), không dùng để viết hợp đồng thông minh phổ biến. | Dùng chung một ngôn ngữ và mô hình số học giữa bot ngoài chuỗi (`alloy`/`revm`) và hợp đồng trên chuỗi (CosmWasm, Solana ở [Chương 72](./chuong_72.md)). |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng dấu phẩy động `f64` để lưu số dư và tính kết quả hoán đổi AMM**:
   - ❌ **Đối mẫu**: Lưu `reserve_x: f64`, `reserve_y: f64` và tính `out = y * (x_in * 0.997) / (x + x_in * 0.997)` — khiến sai số làm tròn 53-bit phá vỡ bất biến $k$ ở các giá trị lớn và không thể đối chiếu từng đơn vị `wei` với hợp đồng thông minh trên chuỗi.
   - ✅ **Chuẩn mực**: Giữ mọi số dư và kết quả hoán đổi bằng số nguyên không dấu (`Quantity = u128`, hoặc `U256` ở quy mô sản xuất), dùng phép nhân hệ số `10_000 - fee_bps` và phép chia nguyên làm tròn xuống có lợi cho bể; chỉ ép sang `f64` ở tầng hiển thị `price_x()` hoặc hàm ước lượng.
2. **Đột biến dự trữ bể trước khi kiểm tra điều kiện sàn nhận tối thiểu**:
   - ❌ **Đối mẫu**: Cộng `self.reserve_x += x_in; self.reserve_y -= out;` rồi mới kiểm tra `if out < min_y { return Err(...); }` — nếu quên hoàn tác hoặc xảy ra thoát sớm giữa chừng, trạng thái bể mô phỏng lập tức bị hỏng vĩnh viễn cho các giao dịch kế tiếp trong khối.
   - ✅ **Chuẩn mực**: Tách hàm tính thuần túy `try_swap_x_for_y(&self, x_in)` không đột biến trạng thái; trong `swap_x_for_y(&mut self, ...)`, kiểm tra mọi lỗi biên và `out < min_y` hoàn tất rồi mới thực hiện ghi `reserve_x` và `reserve_y`.
3. **Đặt `min_y = 0` hoặc dung sai trượt giá `5%`–`50%` "cho giao dịch khỏi rớt"**:
   - ❌ **Đối mẫu**: Mặc định `min_amount_out(expected, 500)` hoặc `0` khi gửi giao dịch qua mempool công khai để tránh lỗi revert — thực chất đang công bố cho mọi bot MEV biết chúng có thể bóc lột tối đa đúng `5%` hoặc toàn bộ giá trị lệnh của bạn.
   - ✅ **Chuẩn mực**: Tính `min_amount_out(expected_out, tolerance_bps)` với `tolerance_bps` chặt (ví dụ `10–50 bps`, tức `0,1%–0,5%`) kết hợp mempool riêng tư hoặc đấu giá theo lô khi lệnh lớn, coi việc giao dịch tự động *revert* khi bị tấn công là kết quả thành công để bảo toàn vốn.
4. **Dùng thuật toán sắp xếp không ổn định hoặc cấu trúc không tất định khi mô phỏng khối**:
   - ❌ **Đối mẫu**: Lưu mempool trong `HashMap` hoặc sắp xếp bằng `sort_unstable_by_key` theo `priority_fee` — khiến hai lần chạy cùng một bộ dữ liệu có thể đảo thứ tự các giao dịch đồng phí, làm hỏng tính tái lập khi gỡ lỗi chiến lược.
   - ✅ **Chuẩn mực**: Dùng `Vec::sort_by_key(|tx| std::cmp::Reverse(tx.priority_fee))` (ổn định theo chuẩn Rust) và các cấu trúc thứ tự tất định như `BTreeMap` để toàn bộ chuỗi mô phỏng khối khớp từng bit giữa các lần chạy.
5. **Tối ưu khối lượng arbitrage bằng công thức giải tích liên tục bỏ qua phí và làm tròn**:
   - ❌ **Đối mẫu**: Áp công thức đạo hàm liên tục lấy từ sách giáo khoa rồi làm tròn bừa sang số nguyên mà không đánh giá lại qua hàm hoán đổi thật, dẫn tới ước lượng sai lợi nhuận ròng hoặc bỏ sót chi phí gas/CEX khiến bot bắn lệnh lỗ.
   - ✅ **Chuẩn mực**: Chạy tìm kiếm tam phân rời rạc trực tiếp trên chính hàm thực thi `try_swap_y_for_x`, quét tinh chỉnh cục bộ quanh `[lo..=hi]`, và đối chiếu lợi nhuận ròng sau khi trừ toàn bộ chi phí cố định lẫn phí hai đầu trước khi gửi lệnh.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ toàn bộ hàng trăm dòng mã nguồn vào một khối lớn khó theo dõi, năm thí nghiệm độc lập dưới đây bóc tách từng cơ chế vi cấu trúc thị trường thành các chương trình Rust 2024 thuần `std` ngắn gọn. Bạn có thể biên dịch và chạy từng thí nghiệm để quan sát trực tiếp hành vi của đường cong AMM, tổn thất tạm thời, gói tấn công kẹp, tìm kiếm tam phân và bài toán phí gas trước khi đọc giải phẫu kiến trúc hoàn chỉnh của crate [code/ch78/src/main.rs](./code/ch78/src/main.rs).

### Thí nghiệm 1: Bể Tích Không Đổi `x·y = k`, Làm tròn Xuống & Tính Nguyên tử của `min_y`

Thí nghiệm này dựng một bể AMM tối giản dùng số nguyên `u128` với phí `30 bps` (`0,30%`), đo mức trượt giá tăng phi tuyến theo tỷ trọng khối lượng giao dịch so với dự trữ bể, chứng minh bất biến $k_{\text{after}} > k_{\text{before}}$ khi phí dương, và kiểm chứng bể không thay đổi một bit nào khi giao dịch bị từ chối bởi `min_y`.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MiniPool {
    reserve_x: u128,
    reserve_y: u128,
    fee_bps: u32,
}

impl MiniPool {
    fn k(&self) -> u128 {
        self.reserve_x * self.reserve_y
    }

    fn price_x(&self) -> f64 {
        self.reserve_y as f64 / self.reserve_x as f64
    }

    fn try_swap_x_for_y(&self, x_in: u128) -> Option<u128> {
        if x_in == 0 || self.reserve_x == 0 || self.reserve_y == 0 {
            return None;
        }
        let after_fee = x_in * (10_000 - self.fee_bps as u128);
        let num = self.reserve_y * after_fee;
        let den = self.reserve_x * 10_000 + after_fee;
        let out = num / den;
        if out == 0 || out >= self.reserve_y { None } else { Some(out) }
    }

    fn swap_x_for_y(&mut self, x_in: u128, min_y: u128) -> Result<u128, u128> {
        let out = self.try_swap_x_for_y(x_in).unwrap_or(0);
        if out < min_y {
            return Err(out);
        }
        self.reserve_x += x_in;
        self.reserve_y -= out;
        Ok(out)
    }
}

fn main() {
    let mut pool = MiniPool { reserve_x: 1_000_000, reserve_y: 2_000_000_000, fee_bps: 30 };
    let k0 = pool.k();
    let spot0 = pool.price_x();

    for x_in in [100u128, 10_000, 100_000, 500_000] {
        let out = pool.try_swap_x_for_y(x_in).unwrap();
        let exec_p = out as f64 / x_in as f64;
        let slip = (spot0 - exec_p) / spot0 * 100.0;
        println!("đưa vào {x_in:>7} X → nhận {out:>10} Y | giá thực {exec_p:>7.2} | trượt {slip:>5.2}%");
    }

    // Kiểm tra hoàn tác nguyên tử: đòi min_y quá cao không làm thay đổi dự trữ
    let snapshot = pool;
    assert!(pool.swap_x_for_y(10_000, 19_800_000).is_err());
    assert_eq!(pool, snapshot);

    // Thực hiện hoán đổi hợp lệ → hằng số k tăng nhờ phí 0,30%
    let out = pool.swap_x_for_y(10_000, 19_700_000).unwrap();
    assert_eq!(out, 19_743_160);
    assert!(pool.k() > k0);
    println!("Thí nghiệm 1 OK: k tăng từ {k0} lên {}", pool.k());
}
```

### Thí nghiệm 2: Chứng minh Thực nghiệm Tổn thất Tạm thời qua Tái cân bằng Danh mục LP vs HODL

Thay vì chỉ gọi công thức đóng $\frac{2\sqrt{r}}{1+r} - 1$, thí nghiệm thứ hai mô phỏng trực tiếp hai tài khoản khởi đầu cùng `1.000 X` và `2.000.000 Y` tại giá $P_0 = 2.000$. Khi giá đổi theo hệ số $r$, ta tính chính xác dự trữ mới $(x_1, y_1)$ của bể trên đường cong, tính giá trị `V_pool` và `V_hodl`, rồi kiểm chứng sự trùng khớp tuyệt đối với công thức giải tích cũng như tính đối xứng giữa $r$ và $1/r$.

```rust
fn impermanent_loss(r: f64) -> f64 {
    if r <= 0.0 { 0.0 } else { 2.0 * r.sqrt() / (1.0 + r) - 1.0 }
}

fn simulate_lp_vs_hodl(x0: f64, y0: f64, r: f64) -> (f64, f64, f64) {
    let p0 = y0 / x0;
    let p1 = p0 * r;
    // Khi arbitrageur đẩy giá bể về P1: x1 = x0 / sqrt(r), y1 = y0 * sqrt(r)
    let x1 = x0 / r.sqrt();
    let y1 = y0 * r.sqrt();
    let v_pool = x1 * p1 + y1;
    let v_hodl = x0 * p1 + y0;
    let diff_pct = (v_pool - v_hodl) / v_hodl;
    (v_pool, v_hodl, diff_pct)
}

fn main() {
    let (x0, y0) = (1_000.0, 2_000_000.0);
    for r in [0.25f64, 0.5, 1.0, 2.0, 4.0, 10.0] {
        let (v_pool, v_hodl, emp) = simulate_lp_vs_hodl(x0, y0, r);
        let theory = impermanent_loss(r);
        assert!((emp - theory).abs() < 1e-12);
        println!("r={r:>5.2}x | LP={v_pool:>11.0} | HODL={v_hodl:>11.0} | IL={:>6.2}%", emp * 100.0);
    }
    assert!((impermanent_loss(4.0) - impermanent_loss(0.25)).abs() < 1e-12);
    assert!((impermanent_loss(2.0) + 0.0572).abs() < 0.001);
    println!("Thí nghiệm 2 OK: thực nghiệm tái cân bằng khớp 100% công thức IL!");
}
```

### Thí nghiệm 3: Mempool Công khai, Sắp xếp Ổn định theo Phí Ưu tiên & Mô phỏng Kẹp 3 Bước

Thí nghiệm này kết hợp hàng chờ công khai (`order_block` bằng `sort_by_key`) với mô phỏng một gói tấn công kẹp gồm 3 giao dịch (`front-run` $\to$ `victim` $\to$ `back-run`), minh họa rõ ràng cách thay đổi dung sai trượt giá từ `50%` xuống `0,5%` biến một nạn nhân bị bóc lột `28.458.050 Y` thành giao dịch hoàn tác an toàn.

```rust
use std::cmp::Reverse;

#[derive(Debug, Clone)]
struct Tx { sender: &'static str, x_in: u128, min_y: u128, priority_fee: u64 }

fn swap_xy(rx: &mut u128, ry: &mut u128, x_in: u128, min_y: u128) -> Result<u128, u128> {
    let after_fee = x_in * 9_970;
    let out = (*ry * after_fee) / (*rx * 10_000 + after_fee);
    if out < min_y || out >= *ry { return Err(out); }
    *rx += x_in;
    *ry -= out;
    Ok(out)
}

fn swap_yx(rx: &mut u128, ry: &mut u128, y_in: u128) -> u128 {
    let after_fee = y_in * 9_970;
    let out = (*rx * after_fee) / (*ry * 10_000 + after_fee);
    *ry += y_in;
    *rx -= out;
    out
}

fn main() {
    let tie_test = vec![
        Tx { sender: "user_a", x_in: 5_000, min_y: 0, priority_fee: 10 },
        Tx { sender: "user_b", x_in: 5_000, min_y: 0, priority_fee: 10 },
    ];
    let mut ordered_ties = tie_test;
    ordered_ties.sort_by_key(|t| Reverse(t.priority_fee));
    assert_eq!(ordered_ties.iter().map(|t| t.sender).collect::<Vec<_>>(), vec!["user_a", "user_b"]);

    // Mô phỏng tấn công kẹp: nạn nhân đổi 50_000 X (kỳ vọng sạch = 94_965_947 Y)
    let (mut rx_clean, mut ry_clean) = (1_000_000u128, 2_000_000_000u128);
    let clean = swap_xy(&mut rx_clean, &mut ry_clean, 50_000, 0).unwrap();

    for (label, bps) in [("50% lỏng", 5_000u128), ("0.5% chặt", 50u128)] {
        let mut mempool = vec![
            Tx { sender: "victim", x_in: 50_000, min_y: clean * (10_000 - bps) / 10_000, priority_fee: 10 },
            Tx { sender: "bot_fr", x_in: 200_000, min_y: 0, priority_fee: 500 },
        ];
        mempool.sort_by_key(|t| Reverse(t.priority_fee));
        assert_eq!(mempool[0].sender, "bot_fr");

        let (mut rx, mut ry) = (1_000_000u128, 2_000_000_000u128);
        let fr_out = swap_xy(&mut rx, &mut ry, mempool[0].x_in, mempool[0].min_y).unwrap();
        match swap_xy(&mut rx, &mut ry, mempool[1].x_in, mempool[1].min_y) {
            Ok(vic_out) => {
                let recovered = swap_yx(&mut rx, &mut ry, fr_out);
                let profit = recovered as i128 - mempool[0].x_in as i128;
                println!("[{label}] Khớp! Nạn nhân mất {} Y | Bot lãi {profit} X", clean - vic_out);
                assert!(profit > 0);
            }
            Err(would_get) => {
                println!(
                    "[{label}] BỊ CHẶN! Thực nhận {would_get} < min {} → Bot lãi 0 X",
                    mempool[1].min_y
                );
            }
        }
    }
}
```

### Thí nghiệm 4: Tìm kiếm Tam phân Rời rạc cho Arbitrage CEX–DEX & Vùng Chết Phí

Thí nghiệm thứ tư chứng minh hai tính chất trọng yếu của `find_arb`: độ hội tụ nhanh của tìm kiếm tam phân trên không gian `500_000_000` chỉ trong chưa tới `60` bước chia ba, và sự tồn tại của vùng đệm phí `fee_bps` — ở `fee_bps = 30`, giá DEX sau arbitrage dừng lại quanh `1994,01`, trong khi ở `fee_bps = 0`, giá DEX kéo sát lên gần `2000,00`.

```rust
fn try_y_for_x(rx: u128, ry: u128, fee_bps: u32, y_in: u128) -> u128 {
    let after_fee = y_in * (10_000 - fee_bps as u128);
    (rx * after_fee) / (ry * 10_000 + after_fee)
}

fn ternary_arb(rx: u128, ry: u128, fee_bps: u32, cex_price: f64, max_cap: u128) -> (u128, i128, f64) {
    let profit_at = |y_in: u128| -> i128 {
        let x_out = try_y_for_x(rx, ry, fee_bps, y_in);
        (x_out as f64 * cex_price) as i128 - y_in as i128
    };
    let (mut lo, mut hi) = (1u128, max_cap);
    while hi > lo + 2 {
        let m1 = lo + (hi - lo) / 3;
        let m2 = hi - (hi - lo) / 3;
        if profit_at(m1) < profit_at(m2) { lo = m1 + 1; } else { hi = m2 - 1; }
    }
    let best = (lo..=hi).map(|v| (v, profit_at(v))).max_by_key(|&(_, p)| p).unwrap();
    let x_out = try_y_for_x(rx, ry, fee_bps, best.0);
    let price_after = (ry + best.0) as f64 / (rx - x_out) as f64;
    (best.0, best.1, price_after)
}

fn main() {
    let (rx, ry, cex) = (1_000_000u128, 1_900_000_000u128, 2_000.0);
    for fee in [30u32, 0u32] {
        let (qty, profit, p_after) = ternary_arb(rx, ry, fee, cex, 500_000_000);
        println!("fee={fee:>2} bps → y_in={qty:>10} Y | lãi={profit:>9} Y | giá DEX sau={p_after:.2}");
        assert!(profit > 0);
        let expected_stop = cex * (1.0 - fee as f64 / 10_000.0);
        assert!((p_after - expected_stop).abs() < 0.5);
    }
}
```

### Thí nghiệm 5: Chênh lệch giá Thực chiến qua Cổng Gas Cố định & Chia Lệnh Hai Bể

Thí nghiệm cuối cùng nối liền lý thuyết arbitrage vào điều kiện vận hành thật: một độ lệch giá nhỏ (`1.985` so với `2.000`) vẫn cho lợi nhuận gộp dương trên giấy, nhưng sẽ trở thành **lỗ ròng** sau khi trừ phí gas cố định và phí CEX; đồng thời, khi buộc phải hoán đổi lớn trên AMM, chia đôi `100.000 X` qua hai bể giống nhau luôn thu về nhiều $Y$ hơn hẳn so với dồn cả vào một bể.

```rust
fn try_swap(rx: u128, ry: u128, x_in: u128) -> u128 {
    let after_fee = x_in * 9_970;
    (ry * after_fee) / (rx * 10_000 + after_fee)
}

fn main() {
    // 1. Tác động của phí gas cố định lên cơ hội arbitrage nhỏ
    let gross_profit_small: i128 = 45_000;
    let cex_taker_fee: i128 = 12_000;
    let fixed_gas_y: i128 = 50_000;
    let net_profit = gross_profit_small - cex_taker_fee - fixed_gas_y;
    println!("Cơ hội nhỏ: lãi gộp {gross_profit_small} → lãi ròng sau phí CEX & gas = {net_profit}");
    assert!(net_profit < 0, "cơ hội nhỏ bị phí gas cố định nuốt sạch!");

    // 2. Định tuyến chia đôi lệnh 100_000 X qua hai bể giống nhau vs dồn 1 bể
    let (rx, ry) = (1_000_000u128, 2_000_000_000u128);
    let single = try_swap(rx, ry, 100_000);
    let split = try_swap(rx, ry, 50_000) + try_swap(rx, ry, 50_000);
    println!("1 bể: {single} Y  |  chia 2 bể: {split} Y  (lợi hơn +{} Y)", split - single);
    assert!(split > single);
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch78/src/main.rs](./code/ch78/src/main.rs))**: Triển khai đầy đủ động cơ vi cấu trúc thị trường blockchain gồm bể thanh khoản tích không đổi (`Pool`), tính tổn thất tạm thời (`impermanent_loss`), mô phỏng mempool và tấn công kẹp lệnh (`order_block`, `simulate_sandwich`), và bộ giải arbitrage CEX–DEX (`find_arb`) bằng **Rust 2024 thuần `std`** với `#![forbid(unsafe_code)]`, `0` cảnh báo mã chết, `0` phụ thuộc ngoài và **`29` bài kiểm thử đơn vị tất định**. Chạy chương trình minh họa từ thư mục `code/` bằng `cargo run -p ch78` và kiểm thử toàn bộ bất biến bằng `cargo test -p ch78` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch78` & Bất biến Kỹ thuật

Toàn bộ tệp [code/ch78/src/main.rs](./code/ch78/src/main.rs) tổ chức bốn nhóm cấu trúc và hàm cốt lõi nối liền thành một mạch kiểm chứng chặt chẽ:

1. **Nhóm Bể AMM (`Quantity`, `Pool`, `SwapError`)**: Sử dụng `Quantity = u128` cố định. Các phương thức thuần đọc `k`, `price_x`, `try_swap_x_for_y`, `try_swap_y_for_x`, `slippage` tách bạch khỏi hai hàm đột biến có kiểm tra bảo vệ `swap_x_for_y` và `swap_y_for_x`. Chuỗi `11` bài kiểm thử đầu tiên xác minh mọi bất biến sống còn: $k$ không bao giờ giảm, `fee = 0` giữ $k$ ổn định gần tuyệt đối, lượng đầu vào lớn hơn cho giá hiệu dụng xấu hơn, không thể rút cạn bể ở đầu vào hữu hạn, đổi hai chiều chịu lỗ phí kép, và giao dịch chạm ngưỡng `SlippageTooHigh` không để lại bất kỳ thay đổi nào lên dự trữ.
2. **Nhóm Rủi ro LP (`impermanent_loss`)**: Cài đặt công thức $\frac{2\sqrt{r}}{1+r} - 1$ kèm rào chắn biên cho `price_ratio <= 0.0`, được xác thực bởi `5` bài kiểm thử về giá trị âm, tính bằng `0` tại `r = 1.0`, đối xứng qua $1/r$ và mốc `~5,72%` tại `r = 2.0`, `20%` tại `r = 4.0`.
3. **Nhóm Mempool & MEV (`PendingTx`, `order_block`, `SandwichOutcome`, `simulate_sandwich`, `min_amount_out`)**: Mô hình hóa sắp xếp khối theo `Reverse(priority_fee)` ổn định, mô phỏng chính xác 3 pha tấn công kẹp và đo tác động của ngưỡng bảo vệ `min_y`, được khóa chặt bởi `6` bài kiểm thử từ trường hợp không bảo vệ (`min_y = 0`), bảo vệ chặt (`0,5%`), xu hướng thiệt hại tăng khi nới lỏng trượt giá, tới tác dụng phòng vệ của bể thanh khoản sâu.
4. **Nhóm Arbitrage CEX–DEX (`ArbOpportunity`, `find_arb`)**: Chạy tìm kiếm tam phân 200 bước kết hợp quét cục bộ để tìm chính xác khối lượng $Y$ tối đa hóa lợi nhuận khi DEX rẻ hơn CEX, được kiểm chứng qua `7` bài kiểm thử bao gồm vùng không cơ hội khi giá bằng hoặc DEX đắt hơn, vốn bằng `0`, sự hội tụ giá DEX về sát CEX, kiểm chứng tính tối ưu cục bộ quanh `optimal_quantity` và tính đơn điệu lợi nhuận theo độ lệch giá.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi chuyển từ thử nghiệm nhanh bằng các biến số thực rời rạc sang xây dựng động cơ AMM/MEV chặt kiểu bằng Rust 2024, các lỗi kinh điển dưới đây thường xuất hiện trực tiếp từ bộ kiểm tra kiểu và trình kiểm tra mượn của `rustc`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân trong miền AMM / MEV / Arbitrage | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0308`** | ``expected `u128`, found `f64` `` | Truyền trực tiếp biến giá thực (`cex_price: f64`) vào các hàm nhận `Quantity` (`u128`) như `swap_x_for_y` hoặc cộng thẳng `reserve_y + cex_price`. | Giữ toàn bộ dự trữ và đầu vào/đầu ra ở dạng số nguyên `Quantity`; chỉ quy đổi tường minh ở ranh giới công thức ước lượng bằng `as f64` / `as i128`. |
| **`E0277`** | ``the trait bound `f64: Ord` is not satisfied`` | Cố gọi `pools.sort_by_key(\|p\| p.price_x())` để tìm bể rẻ nhất — vì `f64` chứa `NaN` nên không cài đặt quan hệ thứ tự toàn phần `Ord`. | Chuyển sang `sort_by(\|a, b\| a.price_x().total_cmp(&b.price_x()))`, hoặc so sánh trực tiếp bằng tích chéo số nguyên `u128` (`a.reserve_y * b.reserve_x`) để tránh hoàn toàn `f64`. |
| **`E0596`** | ``cannot borrow `pool` as mutable, as it is not declared as mutable`` | Gọi `pool.swap_x_for_y(...)` lên một bể khai báo bất biến (`let pool = ...;`), hoặc cố sửa trạng thái bể gốc bên trong `find_arb(&Pool)` chỉ nhận tham chiếu đọc. | Khai báo `let mut pool = ...;` nếu muốn thực hiện giao dịch thật, hoặc nhân bản bản sao cục bộ trên stack `let mut sim = *pool;` trong hàm mô phỏng. |
| **`E0382`** | ``borrow of moved value: `mempool` `` | Truyền thẳng `mempool: Vec<PendingTx>` vào `order_block(mempool)` (hàm chiếm quyền sở hữu `Vec`), rồi sau đó lại đọc `mempool.len()` để đối chiếu trước/sau. | Nhận kết quả trả về của `order_block` (`let ordered = order_block(mempool);`), hoặc sửa chữ ký hàm sang nhận lát cắt khả biến `&mut [PendingTx]` để sắp xếp tại chỗ. |
| **`E0369` / Hoảng loạn tràn âm** | Trừ hai số nguyên không dấu `u128` khi tính lợi nhuận lỗ | Viết `recovered - attack_capital` trực tiếp trên `u128` khi giao dịch back-run bị lỗ, gây lỗi tràn dưới (*underflow panic*) ở chế độ debug. | Ép kiểu rộng sang số nguyên có dấu `i128` trước khi thực hiện phép trừ (`recovered as i128 - attack_capital as i128`) như trong `simulate_sandwich` và `find_arb`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch đoạn mã mô phỏng hai lỗi thường gặp ở tầng định kiểu (`E0308` trộn `Quantity` với `f64`, và `E0277` gọi `sort_by_key` trên giá `f64`), trình biên dịch dừng ngay ở pha kiểm tra kiểu và trait trước khi sinh bất kỳ byte mã máy nào:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Type Check & Trait Resolution):
struct Pool { reserve_x: u128, reserve_y: u128 }
impl Pool {
    fn price_x(&self) -> f64 { self.reserve_y as f64 / self.reserve_x as f64 }
    fn swap_x_for_y(&mut self, x_in: u128) -> u128 { self.reserve_x += x_in; x_in }
}

fn main() {
    let mut pool = Pool { reserve_x: 1_000_000, reserve_y: 2_000_000_000 };
    let cex_price: f64 = 2_000.0;
    let _bad: u128 = pool.swap_x_for_y(cex_price);

    let mut pools = vec![Pool { reserve_x: 100, reserve_y: 200 }];
    pools.sort_by_key(|p| p.price_x());
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0308]: mismatched types
  --> src/main.rs:11:40
   |
11 |     let _bad: u128 = pool.swap_x_for_y(cex_price);
   |                           ------------ ^^^^^^^^^ expected `u128`, found `f64`
   |                           |
   |                           arguments to this function are incorrect
   |
note: method defined here
  --> src/main.rs:4:8
   |
 4 |     fn swap_x_for_y(&mut self, x_in: u128) -> u128 {
   |        ^^^^^^^^^^^^            ----------

error[E0277]: the trait bound `f64: Ord` is not satisfied
   --> src/main.rs:14:11
    |
14  |     pools.sort_by_key(|p| p.price_x());
    |           ^^^^^^^^^^^ the trait `Ord` is not implemented for `f64`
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
```

Tương tự, khi sửa hai lỗi trên để mã đi qua pha kiểm tra kiểu vào tới pha **Borrow Checker**, đoạn mã dưới đây minh họa lỗi quên `mut` khi đột biến trạng thái bể (`E0596`) và lỗi dùng lại `Vec<PendingTx>` sau khi đã chuyển quyền sở hữu vào hàm sắp xếp khối (`E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Borrow Checker):
struct Pool { reserve_x: u128, reserve_y: u128 }
impl Pool {
    fn swap_x_for_y(&mut self, x_in: u128) -> u128 { self.reserve_x += x_in; x_in }
}
struct PendingTx { priority_fee: u64 }
fn order_block(mut mempool: Vec<PendingTx>) -> Vec<PendingTx> {
    mempool.sort_by_key(|tx| std::cmp::Reverse(tx.priority_fee));
    mempool
}

fn main() {
    let pool = Pool { reserve_x: 1_000_000, reserve_y: 2_000_000_000 };
    let _ = pool.swap_x_for_y(10_000);

    let mempool = vec![PendingTx { priority_fee: 10 }];
    let _ordered = order_block(mempool);
    println!("{}", mempool.len());
}
```

Đầu ra chẩn đoán tương ứng từ `rustc --edition 2024`:

```text
error[E0596]: cannot borrow `pool` as mutable, as it is not declared as mutable
  --> src/main.rs:13:13
   |
13 |     let _ = pool.swap_x_for_y(10_000);
   |             ^^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
12 |     let mut pool = Pool { reserve_x: 1_000_000, reserve_y: 2_000_000_000 };
   |         +++

error[E0382]: borrow of moved value: `mempool`
  --> src/main.rs:17:20
   |
15 |     let mempool = vec![PendingTx { priority_fee: 10 }];
   |         ------- move occurs because `mempool` has type `Vec<PendingTx>`, which does not implement the `Copy` trait
16 |     let _ordered = order_block(mempool);
   |                                ------- value moved here
17 |     println!("{}", mempool.len());
   |                    ^^^^^^^ value borrowed here after move
   |
note: consider changing this parameter type in function `order_block` to borrow instead if owning the value isn't necessary
  --> src/main.rs:6:29
   |
 6 | fn order_block(mut mempool: Vec<PendingTx>) -> Vec<PendingTx> {
   |    -----------              ^^^^^^^^^^^^^^ this parameter takes ownership of the value
```

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 Điểm cốt lõi cần ghi nhớ

1. **Đường cong `x·y = k` và số học nguyên `u128` là nền tảng tối giản của AMM**: Không cần lưu sổ lệnh hay trạng thái phức tạp, giá tự suy ra từ tỉ lệ dự trữ, phép chia làm tròn xuống luôn bảo vệ bể khỏi rút cạn bụi, và phí giao dịch khiến hằng số $k$ tăng đơn điệu theo thời gian.
2. **Tổn thất tạm thời là chi phí của việc cung cấp thanh khoản thụ động**: Công thức $\frac{2\sqrt{r}}{1+r} - 1$ luôn $\le 0$, đối xứng giữa $r$ và $1/r$, và biến thành lỗ thực hiện vĩnh viễn ngay khi rút vốn ở mức giá khác ban đầu nếu doanh thu phí không bù đắp được chi phí tái cân bằng LVR.
3. **Mempool công khai biến thứ tự giao dịch thành hàng hóa đấu giá (`MEV`)**: Vì người xây khối xếp thứ tự theo `priority_fee` thay vì thời gian đến, mọi giao dịch hoán đổi lộ thiên đều có nguy cơ bị kẹp giữa hai giao dịch front-run và back-run thành một gói nguyên tử.
4. **Sàn nhận tối thiểu chặt (`min_amount_out`) là hàng rào bảo vệ cứng duy nhất trên chuỗi**: Thiết lập dung sai trượt giá hợp lý (ví dụ `0,5%`) khiến mọi nỗ lực kẹp vượt ngưỡng tự động kích hoạt *revert* giao dịch nạn nhân, triệt tiêu lợi nhuận của kẻ tấn công; trong khi mempool riêng tư hay đấu giá theo lô giúp giảm nhẹ thêm ở tầng định tuyến.
5. **Arbitrage CEX–DEX là bài toán tối ưu lợi nhuận lõm có ngưỡng vùng chết phí**: Tìm kiếm tam phân rời rạc trực tiếp trên hàm thực thi `try_swap_y_for_x` hội tụ chắc chắn tới khối lượng tối ưu, kéo giá DEX tiến về sát giá CEX tới đúng biên vùng phí không thể arbitrage và phải vượt qua chi phí gas cố định trước khi thực thi.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ định tuyến Tách lệnh Đa bể `SplitRouter`)**:
   Sử dụng `Pool` và `Quantity` của crate `ch78`:
   - Xây dựng `pub struct SplitRouter { pub pools: Vec<Pool> }`.
   - Cài đặt `pub fn split_order(&self, total: Quantity, slices: usize) -> Vec<Quantity>`: chia tổng khối lượng `total` thành `slices` lát (lát cuối nhận thêm phần dư `total % slices` để không thất thoát một đơn vị đầu vào nào), lần lượt mô phỏng thử `try_swap_x_for_y` trên từng bể bản sao để đưa lát tiếp theo vào bể đang cho giá tốt nhất và cập nhật trạng thái bể mô phỏng đó ngay sau mỗi lát.
   - Cài đặt `pub fn total_received(&self, parts: &[Quantity]) -> Quantity` để tính tổng lượng $Y$ nhận được khi phân bổ theo `parts`.
   - Viết `#[test]` và `fn main()` chứng minh với hai bể giống nhau, việc tách lệnh `100_000 X` qua `SplitRouter` (`slices = 20`) chia đều về `~50/50` và thu được nhiều $Y$ hơn hẳn so với dồn toàn bộ vào một bể.

2. **Bài tập 2 (Trung bình — Bộ giải Đấu giá theo Lô kiểu CoW Swap `solve_batch`)**:
   Sử dụng `Pool` và `Quantity` của crate `ch78`:
   - Định nghĩa `pub struct BatchOrder { pub buys_x: bool, pub quantity: Quantity, pub limit_price: f64 }` và `pub struct BatchResult { pub clearing_price: f64, pub direct_match: Quantity, pub residual_to_pool: Quantity, pub matched_orders: usize, pub fee_saved_y: f64 }`.
   - Viết `pub fn solve_batch(orders: &[BatchOrder], pool: &Pool) -> BatchResult`: lấy `clearing_price = pool.price_x()`, lọc các lệnh mua đạt chuẩn (`buys_x && limit_price >= clearing_price`) và lệnh bán đạt chuẩn (`!buys_x && limit_price <= clearing_price`), khớp trực tiếp tối đa phần **trùng hợp mong muốn** (`direct_match = total_buy.min(total_sell)`), chỉ đẩy phần chênh lệch dư `residual_to_pool` qua `pool` (và xác minh nếu có phần dư thì lượng dư đó thực sự có thể hoán đổi qua `try_swap_*`), đồng thời tính lượng phí bể tiết kiệm được trên phần `direct_match` (`direct_match as f64 * clearing_price * (pool.fee_bps as f64 / 10_000.0)`).
   - Viết `#[test]` và `fn main()` kiểm chứng cả ba kịch bản: khớp cân bằng tuyệt đối `direct_match` (`residual = 0`), khớp một phần còn dư chảy vào bể, và loại bỏ lệnh có `limit_price` không đạt giá thanh toán chung.

3. **Bài tập 3 (Nâng cao — Động cơ Arbitrage CEX–DEX Hai chiều Kèm Phí CEX & Ngưỡng Gas `evaluate_two_way_arb`)**:
   Sử dụng `Pool`, `Quantity` và cấu trúc của crate `ch78`:
   - Định nghĩa `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ArbDirection { BuyXOnDexSellOnCex, SellXOnDexBuyOnCex }` và `#[derive(Debug, Clone, PartialEq)] pub struct TwoWayArb { pub direction: ArbDirection, pub dex_input_amount: Quantity, pub gross_profit_y: i128, pub net_profit_y: i128, pub dex_price_before: f64, pub dex_price_after: f64 }`.
   - Cài đặt `pub fn evaluate_two_way_arb(pool: &Pool, cex_price: f64, max_x_cap: Quantity, max_y_cap: Quantity, cex_fee_bps: u32, gas_cost_y: i128) -> Option<TwoWayArb>`:
     - Nếu `pool.price_x() < cex_price`: tìm `y_in` tối ưu trong `[1, max_y_cap]` bằng tìm kiếm tam phân + quét cục bộ để mua `x_out` trên DEX (`try_swap_y_for_x`), tính tiền bán ròng trên CEX đã trừ phí `cex_fee_bps`: `proceeds = x_out as f64 * cex_price * (1.0 - cex_fee_bps as f64 / 10_000.0)`.
     - Nếu `pool.price_x() > cex_price`: tìm `x_in` tối ưu trong `[1, max_x_cap]` để bán `X` lấy `y_out` trên DEX (`try_swap_x_for_y`), tính chi phí mua bù `X` trên CEX đã cộng phí `cex_fee_bps`: `cost = x_in as f64 * cex_price * (1.0 + cex_fee_bps as f64 / 10_000.0)`.
     - Chỉ trả `Some(TwoWayArb { .. })` khi `net_profit_y = gross_profit_y - gas_cost_y > 0`; ngược lại (hoặc khi rơi vào vùng chết phí / gas lớn hơn lãi) trả `None`.
   - Viết `#[test]` và `fn main()` kiểm chứng cả hai chiều (`DEX < CEX` kéo giá lên, `DEX > CEX` kéo giá xuống), vùng chết phí không sinh lãi (`None`), và trường hợp `gas_cost_y` nuốt hết lợi nhuận gộp (`None`).

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy nhân bản `let mut sim = self.pools.clone();` trước vòng lặp chia lát. Với lát thứ `step in 0..slices`, tính lượng đưa vào cho lát hiện tại bằng `let amt = if step + 1 == slices { base_slice + remainder } else { base_slice };`, tìm chỉ số bể `i` có `sim[i].try_swap_x_for_y(amt)` lớn nhất, cập nhật `let _ = sim[i].swap_x_for_y(amt, 0);` và cộng `parts[i] += amt;`. Vì đường cong nhận được là hàm lõm, mỗi lát mới đều tự động tránh bể vừa bị đẩy trượt giá ở lát trước.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub struct SplitRouter {
    pub pools: Vec<Pool>,
}

impl SplitRouter {
    /// Chia tham lam theo từng lát: mỗi lát đi vào bể đang cho giá tốt nhất.
    /// Vì hàm "nhận được theo khối lượng" là lõm, tham lam theo lát hội tụ về
    /// nghiệm tối ưu khi số lát tăng dần.
    pub fn split_order(&self, total: Quantity, slices: usize) -> Vec<Quantity> {
        let mut parts = vec![0 as Quantity; self.pools.len()];
        if slices == 0 || total == 0 || self.pools.is_empty() {
            return parts;
        }
        let mut sim = self.pools.clone();
        let base_slice = total / slices as Quantity;
        let remainder = total % slices as Quantity;

        for step in 0..slices {
            let amt = if step + 1 == slices {
                base_slice + remainder
            } else {
                base_slice
            };
            if amt == 0 {
                continue;
            }
            let mut best = None;
            let mut most: Quantity = 0;
            for (i, pool) in sim.iter().enumerate() {
                if let Ok(out) = pool.try_swap_x_for_y(amt)
                    && (best.is_none() || out > most)
                {
                    most = out;
                    best = Some(i);
                }
            }
            let Some(i) = best else { break };
            let _ = sim[i].swap_x_for_y(amt, 0);
            parts[i] += amt;
        }
        parts
    }

    pub fn total_received(&self, parts: &[Quantity]) -> Quantity {
        let mut sim = self.pools.clone();
        let pool_count = sim.len();
        parts
            .iter()
            .enumerate()
            .filter(|(i, v)| *i < pool_count && **v > 0)
            .filter_map(|(i, &v)| sim[i].swap_x_for_y(v, 0).ok())
            .sum()
    }
}

#[test]
fn exercise_1_split_router_beats_single_pool() {
    let p1 = Pool::new(1_000_000, 2_000_000_000, 30);
    let p2 = Pool::new(1_000_000, 2_000_000_000, 30);
    let router = SplitRouter { pools: vec![p1, p2] };

    let total = 100_000;
    let parts = router.split_order(total, 20);
    assert_eq!(parts.iter().sum::<Quantity>(), total);
    assert_eq!(parts[0], 50_000);
    assert_eq!(parts[1], 50_000);

    let split_out = router.total_received(&parts);
    let single_out = p1.try_swap_x_for_y(total).unwrap();
    assert!(
        split_out > single_out,
        "chia bể phải nhận nhiều hơn ({split_out} > {single_out})"
    );
}

fn main() {
    let p1 = Pool::new(1_000_000, 2_000_000_000, 30);
    let p2 = Pool::new(1_000_000, 2_000_000_000, 30);
    let router = SplitRouter { pools: vec![p1, p2] };
    let parts = router.split_order(100_000, 20);
    let split_out = router.total_received(&parts);
    let single_out = p1.try_swap_x_for_y(100_000).unwrap();
    println!(
        "Bài tập 1 hoàn tất: phân bổ {:?} → nhận {split_out} Y (tăng +{} Y so với 1 bể)",
        parts,
        split_out - single_out
    );
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Lọc các lệnh có `limit_price` tương thích với `clearing_price = pool.price_x()`. Tính tổng `total_buy` (lượng X cần mua) và `total_sell` (lượng X cần bán). Phần trùng hợp mong muốn là `direct_match = total_buy.min(total_sell)`, phần chênh lệch là `residual = total_buy.max(total_sell) - direct_match`. Lưu ý kiểm tra phần dư trên `pool`: nếu bên bán dư (`total_sell > total_buy`), gọi `pool.try_swap_x_for_y(residual)`; nếu bên mua dư (`total_buy > total_sell`), ước lượng lượng `Y` tương ứng `((residual as f64) * clearing_price) as Quantity` để kiểm tra qua `pool.try_swap_y_for_x(...)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone)]
pub struct BatchOrder {
    pub buys_x: bool,
    pub quantity: Quantity,
    pub limit_price: f64,
}

#[derive(Debug, PartialEq)]
pub struct BatchResult {
    pub clearing_price: f64,
    pub direct_match: Quantity,
    pub residual_to_pool: Quantity,
    pub matched_orders: usize,
    pub fee_saved_y: f64,
}

pub fn solve_batch(orders: &[BatchOrder], pool: &Pool) -> BatchResult {
    let clearing_price = pool.price_x();

    let buys: Vec<&BatchOrder> = orders
        .iter()
        .filter(|o| o.buys_x && o.quantity > 0 && o.limit_price >= clearing_price)
        .collect();
    let sells: Vec<&BatchOrder> = orders
        .iter()
        .filter(|o| !o.buys_x && o.quantity > 0 && o.limit_price <= clearing_price)
        .collect();

    let total_buy: Quantity = buys.iter().map(|o| o.quantity).sum();
    let total_sell: Quantity = sells.iter().map(|o| o.quantity).sum();

    // Phần trùng hợp mong muốn (CoW): khớp trực tiếp 1-1 không qua bể AMM
    let direct_match = total_buy.min(total_sell);
    let raw_residual = total_buy.max(total_sell) - direct_match;

    // Kiểm tra phần dư thực sự có khả năng định tuyến qua bể nếu > 0
    let residual_to_pool = if raw_residual == 0 {
        0
    } else if total_sell > total_buy {
        if pool.try_swap_x_for_y(raw_residual).is_ok() {
            raw_residual
        } else {
            0
        }
    } else {
        let y_est = (raw_residual as f64 * clearing_price) as Quantity;
        if pool.try_swap_y_for_x(y_est).is_ok() {
            raw_residual
        } else {
            0
        }
    };

    let fee_saved_y =
        direct_match as f64 * clearing_price * (pool.fee_bps as f64 / 10_000.0);

    BatchResult {
        clearing_price,
        direct_match,
        residual_to_pool,
        matched_orders: buys.len() + sells.len(),
        fee_saved_y,
    }
}

#[test]
fn exercise_2_batch_auction_eliminates_mev_and_saves_fees() {
    let pool = Pool::new(1_000_000, 2_000_000_000, 30);
    let orders = vec![
        BatchOrder { buys_x: true, quantity: 30_000, limit_price: 2_050.0 },
        BatchOrder { buys_x: false, quantity: 20_000, limit_price: 1_990.0 },
        BatchOrder { buys_x: false, quantity: 10_000, limit_price: 2_000.0 },
        // Lệnh mua giới hạn quá thấp (1_950 < 2_000) bị loại khỏi lô
        BatchOrder { buys_x: true, quantity: 50_000, limit_price: 1_950.0 },
    ];
    let res = solve_batch(&orders, &pool);
    assert_eq!(res.direct_match, 30_000);
    assert_eq!(res.residual_to_pool, 0);
    assert_eq!(res.matched_orders, 3);
    assert!((res.fee_saved_y - 180_000.0).abs() < 1e-6);

    // Kịch bản có dư bên bán chảy xuống bể
    let imbalanced = vec![
        BatchOrder { buys_x: true, quantity: 10_000, limit_price: 2_020.0 },
        BatchOrder { buys_x: false, quantity: 25_000, limit_price: 1_980.0 },
    ];
    let res2 = solve_batch(&imbalanced, &pool);
    assert_eq!(res2.direct_match, 10_000);
    assert_eq!(res2.residual_to_pool, 15_000);
    assert_eq!(res2.matched_orders, 2);
}

fn main() {
    let pool = Pool::new(1_000_000, 2_000_000_000, 30);
    let orders = vec![
        BatchOrder { buys_x: true, quantity: 40_000, limit_price: 2_010.0 },
        BatchOrder { buys_x: false, quantity: 25_000, limit_price: 1_990.0 },
    ];
    let res = solve_batch(&orders, &pool);
    println!(
        "Bài tập 2 hoàn tất: clearing={:.2}, direct_match={}, residual={}, tiết kiệm {:.2} Y phí bể",
        res.clearing_price, res.direct_match, res.residual_to_pool, res.fee_saved_y
    );
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Hãy tách một hàm trợ giúp tìm kiếm tam phân chung `maximize_concave(max_cap: Quantity, f: impl Fn(Quantity) -> i128) -> Option<(Quantity, i128)>` để tái sử dụng cho cả hai chiều mà không lặp lại vòng lặp tam phân. Với chiều `BuyXOnDexSellOnCex`, biến tối ưu là `y_in` truyền vào `pool.try_swap_y_for_x(y_in)` và lãi gộp là `(x_out as f64 * cex_price * (1.0 - cex_fee_rate)) as i128 - y_in as i128`. Với chiều `SellXOnDexBuyOnCex`, biến tối ưu là `x_in` truyền vào `pool.try_swap_x_for_y(x_in)` và lãi gộp là `y_out as i128 - (x_in as f64 * cex_price * (1.0 + cex_fee_rate)) as i128`. Cuối cùng trừ `gas_cost_y` và chỉ trả về `Some(...)` khi `net_profit_y > 0`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArbDirection {
    BuyXOnDexSellOnCex,
    SellXOnDexBuyOnCex,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TwoWayArb {
    pub direction: ArbDirection,
    pub dex_input_amount: Quantity,
    pub gross_profit_y: i128,
    pub net_profit_y: i128,
    pub dex_price_before: f64,
    pub dex_price_after: f64,
}

fn maximize_concave(max_cap: Quantity, eval: impl Fn(Quantity) -> i128) -> Option<(Quantity, i128)> {
    if max_cap == 0 {
        return None;
    }
    let (mut lo, mut hi) = (1u128, max_cap);
    for _ in 0..200 {
        if hi <= lo + 2 {
            break;
        }
        let m1 = lo + (hi - lo) / 3;
        let m2 = hi - (hi - lo) / 3;
        if eval(m1) < eval(m2) {
            lo = m1 + 1;
        } else {
            hi = m2 - 1;
        }
    }
    let mut best = (lo, eval(lo));
    let mut v = lo;
    while v <= hi && v <= lo + 8 {
        let val = eval(v);
        if val > best.1 {
            best = (v, val);
        }
        v += 1;
    }
    if best.1 > 0 { Some(best) } else { None }
}

pub fn evaluate_two_way_arb(
    pool: &Pool,
    cex_price: f64,
    max_x_cap: Quantity,
    max_y_cap: Quantity,
    cex_fee_bps: u32,
    gas_cost_y: i128,
) -> Option<TwoWayArb> {
    let before = pool.price_x();
    if cex_price <= 0.0 || before <= 0.0 {
        return None;
    }
    let fee_rate = cex_fee_bps as f64 / 10_000.0;
    let mut next = *pool;

    let (direction, qty, gross) = if before < cex_price {
        let (y_in, profit) = maximize_concave(max_y_cap, |y_in| match pool.try_swap_y_for_x(y_in) {
            Ok(x_out) => (x_out as f64 * cex_price * (1.0 - fee_rate)) as i128 - y_in as i128,
            Err(_) => i128::MIN,
        })?;
        next.swap_y_for_x(y_in, 0).ok()?;
        (ArbDirection::BuyXOnDexSellOnCex, y_in, profit)
    } else if before > cex_price {
        let (x_in, profit) = maximize_concave(max_x_cap, |x_in| match pool.try_swap_x_for_y(x_in) {
            Ok(y_out) => y_out as i128 - (x_in as f64 * cex_price * (1.0 + fee_rate)) as i128,
            Err(_) => i128::MIN,
        })?;
        next.swap_x_for_y(x_in, 0).ok()?;
        (ArbDirection::SellXOnDexBuyOnCex, x_in, profit)
    } else {
        return None;
    };

    let net = gross - gas_cost_y;
    if net <= 0 {
        return None;
    }
    Some(TwoWayArb {
        direction,
        dex_input_amount: qty,
        gross_profit_y: gross,
        net_profit_y: net,
        dex_price_before: before,
        dex_price_after: next.price_x(),
    })
}

#[test]
fn exercise_3_two_way_arb_handles_both_sides_fees_and_gas() {
    // 1. Chiều DEX rẻ hơn (1800 < 2000)
    let cheap = Pool::new(1_000_000, 1_800_000_000, 30);
    let arb1 = evaluate_two_way_arb(&cheap, 2_000.0, 500_000, 500_000_000, 10, 50_000).unwrap();
    assert_eq!(arb1.direction, ArbDirection::BuyXOnDexSellOnCex);
    assert!(arb1.net_profit_y > 0);
    assert!(arb1.dex_price_after > arb1.dex_price_before && arb1.dex_price_after < 2_000.0);

    // 2. Chiều DEX đắt hơn (2200 > 2000)
    let dear = Pool::new(1_000_000, 2_200_000_000, 30);
    let arb2 = evaluate_two_way_arb(&dear, 2_000.0, 500_000, 500_000_000, 10, 50_000).unwrap();
    assert_eq!(arb2.direction, ArbDirection::SellXOnDexBuyOnCex);
    assert!(arb2.net_profit_y > 0);
    assert!(arb2.dex_price_after < arb2.dex_price_before && arb2.dex_price_after > 2_000.0);

    // 3. Nằm trong vùng chết phí (1996 vs 2000 với phí bể 30 bps + CEX 10 bps) → None
    let in_band = Pool::new(1_000_000, 1_996_000_000, 30);
    assert!(evaluate_two_way_arb(&in_band, 2_000.0, 500_000, 500_000_000, 10, 0).is_none());

    // 4. Phí gas cố định lớn hơn lãi gộp → từ chối thực thi (None)
    assert!(
        evaluate_two_way_arb(&cheap, 2_000.0, 500_000, 500_000_000, 10, arb1.gross_profit_y + 1)
            .is_none()
    );
}

fn main() {
    let cheap = Pool::new(1_000_000, 1_800_000_000, 30);
    let dear = Pool::new(1_000_000, 2_200_000_000, 30);
    let r1 = evaluate_two_way_arb(&cheap, 2_000.0, 500_000, 500_000_000, 10, 50_000).unwrap();
    let r2 = evaluate_two_way_arb(&dear, 2_000.0, 500_000, 500_000_000, 10, 50_000).unwrap();
    println!(
        "Bài tập 3 hoàn tất:\n  - Chiều 1 ({:?}): nạp {} Y → lãi ròng {} Y (DEX {:.2} → {:.2})\n  - Chiều 2 ({:?}): nạp {} X → lãi ròng {} Y (DEX {:.2} → {:.2})",
        r1.direction, r1.dex_input_amount, r1.net_profit_y, r1.dex_price_before, r1.dex_price_after,
        r2.direction, r2.dex_input_amount, r2.net_profit_y, r2.dex_price_before, r2.dex_price_after
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Martin Thompson et al. — *LMAX Disruptor: High Performance Alternative to Bounded Queues* (2011) & Gil Tene — *HdrHistogram / How NOT to Measure Latency*.
2. Nasdaq / CME Group — *ITCH 5.0 / OUCH / SBE Binary Market Data Protocol Specifications*.
3. Haydn Adams et al. — *Uniswap v2/v3 Core Whitepaper* (`x * y = k` AMM) & Philip Daian et al. — *Flash Boys 2.0: MEV and Consensus Instability* (IEEE S&P, 2020).
