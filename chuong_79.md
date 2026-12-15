# Chương 79: Tăng tốc phần cứng — Tư duy FPGA cho giao dịch (Hardcaml / RHDL)

## Giới thiệu & Mục tiêu học tập

Tại [Chương 74](./chuong_74.md), chúng ta đã vắt kiệt từng nanosecond của phần mềm chạy trên CPU hiện đại: thay thế phân bổ Heap bằng bể đối tượng cố định chỉ số, triệt tiêu chia sẻ giả bằng căn lề dòng cache `64` byte, loại bỏ khóa hệ điều hành bằng vòng đệm SPSC Disruptor, và sắp xếp bộ nhớ dạng cột (*SoA*) để tận dụng băng thông RAM. Thế nhưng khi đặt bảng **ngân sách độ trễ *tick-to-trade*** lên bàn mổ theo **Định luật Amdahl**, một sự thật vật lý không thể chối cãi đã lộ diện:

- Trên hệ thống POSIX thông thường (`3.400 ns`), lời gọi hệ thống gửi gói tin qua nhân hệ điều hành chiếm tới **`44,1%`** (`1.500 ns`).
- Khi đã vứt bỏ nhân hệ điều hành bằng kỹ thuật *kernel bypass* (DPDK hoặc OpenOnload) để đưa toàn bộ phần mềm xuống còn **`~805 ns`**, toàn bộ logic phân tích gói tin, cập nhật sổ lệnh, tính chiến lược, kiểm tra rủi ro và đóng gói lệnh trên CPU chỉ còn **`305 ns`**. Phần đa số áp đảo còn lại — **`~500 ns` (`62,1%`)** — bị khóa cứng trong phần cứng card mạng (NIC) và cặp truyền dữ liệu **PCIe DMA** hai chiều giữa card mạng với RAM hệ thống!

Ngay cả khi bạn viết lại chiến lược bằng hợp ngữ tay và làm cho CPU tính toán trong `0 ns` (nhanh vô hạn về mặt lý thuyết!), tổng độ trễ vẫn kẹt ở **`500 ns`** vì gói tin thị trường bắt buộc phải chui qua cáp quang, đi vào card mạng, vượt qua bus PCIe vào RAM, chờ lõi CPU đọc từ L3/RAM ra thanh ghi, rồi đẩy ngược lệnh qua bus PCIe ra lại dây mạng. Bạn đã chạm phải **bức tường phần cứng của kiến trúc CPU đa dụng**.

Trong các thị trường khớp lệnh nối tiếp theo ưu tiên giá–thời gian (*Price-Time Priority*) tại CME, NASDAQ hay Eurex, cuộc đua không chia đều phần thưởng cho top `10` người nhanh nhất — đó là cuộc chơi **kẻ đến đầu tiên thắng trọn (*winner-takes-all*)**. Khi một báo giá thay đổi làm rung chuyển sổ lệnh ở [Chương 69](./chuong_69.md), hàng chục hãng tạo lập thị trường (*market maker*) cùng phóng gói tin hủy lệnh cũ hoặc chớp cơ hội khớp lệnh ngược. Một hệ thống CPU dù đạt trung bình `800 ns` vẫn liên tục hứng chịu các cú dao động độ trễ (*jitter*) lên tới hàng chục microsecond do ngắt phần cứng, thay đổi trạng thái tiết kiệm điện CPU (*C-state / P-state*), tranh chấp bus bộ nhớ hay trượt dự đoán rẽ nhánh (*branch misprediction*). Thẻ **FPGA SmartNIC** đặt thẳng vào đường truyền mạng (*bump-in-the-wire* hoặc tích hợp MAC/PHY ngay cạnh cổng thu phát quang SFP+/QSFP28) phá vỡ hoàn toàn giới hạn đó: gói tin không bao giờ đặt chân lên bus PCIe hay CPU, mạch logic chuyên dụng xử lý từ lúc byte đầu tiên chạm cổng thu tới lúc lệnh phát ra dây chỉ mất **`20–100 ns`** (cụ thể là **`52 ns`** ứng với `13` chu kỳ ở `250 MHz` trong mô hình đường ống của chương này) — **và quan trọng hơn cả, phương sai độ trễ gần như bằng không**.

Không chỉ thắng ở tốc độ và độ ổn định, tư duy FPGA còn giải quyết trực diện bài toán sinh tử về quản trị rủi ro và an toàn vận hành mà chúng ta đã chạm tới ở [Chương 77](./chuong_77.md):

1. **Thảm họa rẽ nhánh, độ trễ bất định & Bài học Knight Capital (2012 — Thiệt hại \$440 triệu USD)**: Vào ngày 1 tháng 8 năm 2012, chỉ vì một đoạn mã cũ bị kích hoạt nhầm thiếu kiểm soát cổng rủi ro trước giao dịch (*pre-trade risk check*), công ty tạo lập thị trường Knight Capital đã đẩy hàng triệu lệnh lỗi ra sàn NYSE và bốc hơi **\$440 triệu USD** trong vỏn vẹn `45 phút`. Dưới sức ép của các đạo luật giám sát tài chính như **SEC Rule 15c3-5** (*Market Access Rule*) và **MiFID II RTS 6**, mọi lệnh giao dịch đều bắt buộc phải đi qua tầng kiểm tra hạn mức khối lượng, giá trị lệnh, vị thế ròng và công tắc ngắt khẩn cấp (*kill switch*). Nếu thực thi trên phần mềm bằng chuỗi câu lệnh `if ... { return Err(...); }`, hệ thống vừa sinh độ trễ biến thiên theo dữ liệu (kích hoạt sai lệch dự đoán rẽ nhánh), vừa tạo tâm lý muốn tắt bớt kiểm tra trên đường nóng để tiết kiệm nanosecond, lại vừa mắc lỗi "điều kiện trước che khuất toàn bộ vi phạm sau". Trên **FPGA**, mạch kiểm tra rủi ro tổ hợp (`RiskCircuit`) tính **tất cả các điều kiện hoàn toàn song song trong đúng 1 chu kỳ (`4 ns`)** bất kể lệnh hợp lệ hay vi phạm bao nhiêu luật — không có đường vòng, không dao động độ trễ, và không bao giờ rò rỉ thông tin qua kênh phụ thời gian (*timing side-channel*).
2. **Vì sao dùng ngôn ngữ kiểu mạnh (Hardcaml / RHDL) thay vì viết Verilog tay?**: Trước kia, để chạy một chiến lược trên FPGA, kỹ sư phải viết mã Verilog hoặc VHDL cấp thấp — nơi một lỗi nhầm chiều rộng dây `32` bit nối vào `16` bit, một nhánh `case` quên gán giá trị, hay một lỗi tràn số âm ở phép nhân giá trị lệnh có thể âm thầm vượt qua mô phỏng rồi đóng băng mạch thật sau **chu kỳ tổng hợp (*synthesis*) và đặt–nối dây (*Place & Route*) kéo dài hàng giờ đồng hồ**. Hãng giao dịch định lượng **Jane Street** nổi tiếng toàn cầu khi tiên phong xây dựng **Hardcaml** (viết bằng OCaml) để mô tả phần cứng bằng một ngôn ngữ bậc cao có hệ thống kiểu tĩnh chặt chẽ, chạy mô phỏng kiểm thử đơn vị cực nhanh trên CPU trước khi sinh ra mã Verilog RTL sạch. Trong hệ sinh thái Rust, dự án kế nhiệm `rust-hdl` là **RHDL** (Samit Basu — nối tiếp nền tảng thiết kế mạch số từ [Chương 67](./chuong_67.md)) theo đuổi đúng triết lý tương tự: tận dụng trình kiểm tra kiểu của `rustc`, `const generics`, đại số kiểu và `cargo test` để biến **tư duy thiết kế phần cứng song song** thành cấu trúc code an toàn tuyệt đối.

> **Phạm vi mô hình của crate `ch79` ([code/ch79/src/main.rs](./code/ch79/src/main.rs))**: Chương này triển khai trọn vẹn các viên gạch tư duy FPGA cho giao dịch bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài, chạy tất định ngoại tuyến, kèm **`32` bài kiểm thử đơn vị**) mà không cần cài chuỗi công cụ RHDL hay trình tổng hợp Vivado/Quartus nặng hàng chục gigabyte. Mục tiêu của bạn không phải là học thuộc cú pháp Verilog, mà là rèn luyện **tư duy tính toán không gian (*spatial computation*), kiểm soát độ sâu tổ hợp, ước lượng ngân sách chu kỳ và hoạch định kiến trúc lai CPU + FPGA** — những năng lực cốt lõi chuyển dịch thẳng sang Hardcaml, RHDL hay SystemVerilog thực chiến.

Kiến thức trong chương kết nối trực tiếp hai mạch lớn của toàn bộ giáo trình: nối từ biểu diễn bit và tràn số học ([Chương 03](./chuong_03.md)), căn lề và mảng tĩnh ([Chương 09](./chuong_09.md)), tính kết hợp đại số Vị nhóm ([Chương 18](./chuong_18.md)), sổ lệnh và cây tìm kiếm ([Chương 29](./chuong_29.md), [Chương 69](./chuong_69.md)), kiểm thử tính chất tất định ([Chương 55](./chuong_55.md)), nền tảng thiết kế phần cứng số FPGA/LUT/Flip-Flop ([Chương 67](./chuong_67.md)), đến đường ống HFT độ trễ thấp ([Chương 74](./chuong_74.md)), giải mã gói tin nhị phân ([Chương 75](./chuong_75.md)) và cổng rủi ro ([Chương 77](./chuong_77.md)); đồng thời mở đường trực tiếp sang tối ưu CPU/SIMD/GPU ([Chương 80](./chuong_80.md)–[Chương 81](./chuong_81.md)) và hệ sinh thái HFT tích hợp ở [Chương 85](./chuong_85.md) (mọi thuật ngữ chuẩn hóa Việt–Anh tra cứu tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập:
- Phân tích vì sao FPGA phá vỡ trần độ trễ phần mềm bằng cách loại bỏ CPU và bus PCIe khỏi đường nóng.
- Áp dụng mô hình song song không gian để tách trường gói tin và tính cây XOR trong một chu kỳ xung nhịp.
- Thiết kế sổ lệnh nông cố định trong thanh ghi FPGA bằng cây so sánh độ sâu logarit cho hai phía mua bán.
- Xây dựng mạch kiểm tra rủi ro tổ hợp thời gian hằng số không rẽ nhánh để triệt tiêu dao động độ trễ.
- Tính toán độ trễ đường ống và khoảng khởi phát để chọn thiết kế ống nông cho giao dịch tần suất cao.
- Phân tách ranh giới kiến trúc lai giữa FPGA và CPU dựa trên đường nóng cùng tần suất thay đổi chiến lược.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Sự khác biệt lớn nhất khi chuyển từ lập trình Rust/C++ trên CPU sang thiết kế mạch giao dịch trên FPGA không nằm ở cú pháp ngôn ngữ mà ở **mối quan hệ giữa thời gian và không gian**. Hãy hình dung sự tương phản giữa một **nghệ nhân thủ công bậc thầy làm việc một mình trong xưởng** và một **dây chuyền nhà máy cơ khí đúc riêng cho một quy trình duy nhất**:

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG ĐỜI SỐNG: NGHỆ NHÂN CPU (TUẦN TỰ) VS DÂY CHUYỀN FPGA (KHÔNG GIAN)             │
├───────────────────────────────────────────────┬─────────────────────────────────────────────────┤
│  CPU — NGHỆ NHÂN THỦ CÔNG ĐƠN LẺ (TUẦN TỰ)    │  FPGA — NHÀ MÁY DÂY CHUYỀN ĐÚC SẴN (KHÔNG GIAN) │
│  ─────────────────────────────────────────    │  ────────────────────────────────────────────   │
│  • Làm mọi bước lần lượt bằng ĐÚNG MỘT ĐÔI TAY│  • Mỗi công đoạn là MỘT TRẠM VẬT LÝ RIÊNG:      │
│    nạp lệnh → giải mã → đọc byte 0 → byte 1.. │    ┌───────┐ ┌───────┐ ┌────────┐ ┌────────┐    │
│  • Cực kỳ linh hoạt: sáng đan giỏ, chiều rèn  │    │ Tách  │→│ Sổ    │→│ Rủi ro │→│ Đóng   │    │
│    kiếm chỉ bằng cách đổi tờ giấy hướng dẫn.  │    │trường │ │ lệnh  │ │ hằng   │ │ gói    │    │
│  • Nhược điểm: MỌI VIỆC PHẢI XẾP HÀNG. Ngay   │    └───────┘ └───────┘ └────────┘ └────────┘    │
│    cả 8 trường trong 1 gói tin cũng đọc từng  │  • Không linh hoạt, sửa dây chuyền tốn cả giờ,  │
│    mẩu nối tiếp, thỉnh thoảng bị điện thoại   │    NHƯNG KHÔNG CÔNG ĐOẠN NÀO PHẢI CHỜ NHAU.     │
│    reo (OS interrupt) làm đứt mạch hàng chục  │                                                 │
│    ngàn nhịp!                                 │                                                 │
├───────────────────────────────────────────────┴─────────────────────────────────────────────────┤
│  [1] TÁCH 8 TRƯỜNG TRONG 1 CHU KỲ = BẢNG PHÂN CHIA BƯU PHẨM CÓ 8 MÁNG RƠI ĐỒNG THỜI             │
│      • CPU:  Cầm gói hàng 20B → đọc byte 0 → đọc bytes 1..4 → đọc bytes 5..12 → đọc bytes 13..  │
│      • FPGA: Cắt sẵn 4 khe rãnh vật lý trên máng trượt tại đúng vị trí 0, 1..4, 5..12, 13..16   │
│              Khoảnh khắc gói hàng đặt xuống băng chuyền, CẢ 4 TRƯỜNG RƠI XUỐNG CÙNG MỘT LÚC!    │
│                                                                                                 │
│  [2] CÂY XOR RÚT GỌN = GIẢI ĐẤU LOẠI TRỰC TIẾP GIẢM ĐỘ SÂU TỪ n XUỐNG log2(n)                   │
│      • Cách tuần tự (độ sâu 8):   a ⊕ b ⊕ c ⊕ d ⊕ e ⊕ f ⊕ g ⊕ h   (8 tầng nối đuôi liên tiếp)   │
│      • Cây loại trực tiếp (3 vòng): (a⊕b)   (c⊕d)   (e⊕f)   (g⊕h)  ← Tầng 1: 4 cặp đấu CÙNG LÚC │
│                                        \     /         \     /                                  │
│                                        ⊕ (tầng 2)      ⊕ (tầng 2)  ← Tầng 2: 2 cặp đấu CÙNG LÚC │
│                                              \         /                                        │
│                                               ⊕ (tầng 3)           ← Tầng 3: chung kết!         │
│      → Độ sâu cây (3 tầng) quyết định nhịp xung tối đa. Ngắn hơn = chạy đồng hồ nhanh hơn!      │
│                                                                                                 │
│  [3] `if` TRÊN FPGA = TRẠM KIỂM TRA CÓ HAI LÀN CHẠY SONG SONG + CẦN GẠT CHỌN ĐẦU RA             │
│      • Trên CPU: Xe rẽ trái hay rẽ phải? Đoán đúng đi tiếp, đoán sai phải lùi xe xả cả ống!     │
│      • Trên FPGA: Cả hai làn TÍNH TOÁN CÙNG LÚC. Cuối làn có bộ chọn (Multiplexer) gạt lấy 1    │
│        kết quả. Mất diện tích cả 2 làn, NHƯNG MỌI XE RA KHỎI TRẠM ĐÚNG 1 NHỊP — KHÔNG BAO GIỜ   │
│        SAI DỰ ĐOÁN VÀ KHÔNG LỘ XE NÀO CHẬM HƠN XE NÀO!                                          │
│                                                                                                 │
│  [4] ĐỘ TRỄ (LATENCY) VS THÔNG LƯỢNG (THROUGHPUT) = CHIỀU DÀI BĂNG CHUYỀN VS NHỊP XUẤT XƯỞNG    │
│      • Băng chuyền 5 trạm, mỗi trạm 5 ns:                                                       │
│        + ĐỘ TRỄ (1 sản phẩm đi từ đầu đến cuối) = 5 × 5 = 25 ns                                 │
│        + THÔNG LƯỢNG (sau khi đầy dây chuyền)   = 1 sản phẩm mỗi 5 ns (200 triệu sp/giây)       │
│      • Trong HFT, bạn KHÔNG được trả tiền để tạo ra 200 triệu lệnh rác/giây; bạn được trả       │
│        tiền để ĐƠN HÀNG SỐ 1 CHẠM SÀN TRONG ÍT NANOSECOND NHẤT. Vì vậy, ỐNG NGẮN THẮNG!         │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn hình ảnh trên gom trọn linh hồn của thiết kế FPGA cho giao dịch: **mọi phép tính trên mạch điện đều chuyển thời gian thành không gian**. Khi bạn viết hai phép so sánh giá và khối lượng trên CPU, bộ xử lý phải thực hiện từng lệnh một qua thời gian trên cùng một ALU. Khi bạn mô tả hai phép so sánh đó cho FPGA, trình tổng hợp đúc hai bộ so sánh bằng transistor đặt cạnh nhau trên mặt silicon để cả hai hoàn thành trong **cùng một nhịp đồng hồ**. Cái giá phải trả không phải là thời gian chạy — mà là **diện tích silicon (số lượng LUT, flip-flop, DSP)** và **tính cứng nhắc lúc biên dịch** (bộ nhớ không thể giãn nở động như `Vec`, mọi kích thước đều phải chốt trước khi nạp xuống chip).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Tài nguyên Silicon FPGA (`LUT-6`, `Flip-Flop`, `DSP`, `BRAM`), `if` như Bộ chọn & Đường tới hạn

Trong một chương trình phần mềm thông thường, đơn vị chi phí cơ bản mà bạn cân nhắc là số chu kỳ CPU, kích thước Heap và số lần trượt cache L1/L3. Khi bước xuống tầng FPGA (đã giới thiệu cấu trúc vật lý gốc ở [Chương 67](./chuong_67.md)), "đồng tiền" mà bạn tiêu xài ở mỗi dòng code trở thành bốn loại tài nguyên silicon vật lý nằm trên ma trận dây nối lập trình được (*Routing Fabric*):

| Tài nguyên FPGA | Cấu trúc vật lý bên trong | Vai trò trong mạch giao dịch HFT | Ước lượng chi phí cho các khối trong `ch79` |
|---|---|---|---|
| **LUT-6 (*Look-Up Table*)** | Mảng `64` bit SRAM kèm cây chọn địa chỉ cho phép cài đặt **bất kỳ** hàm Boolean `6` biến nào. | Hiện thực hóa logic tổ hợp: cắt trường byte, cây `XOR`, so sánh giá `i64`, cổng `OR`/`AND` rủi ro. | Bộ so sánh `64` bit tốn khoảng `22–64` LUT (nhờ chuỗi mang nhanh carry-chain); một khối `RiskCircuit` hoàn chỉnh tốn dưới `200` LUT. |
| **Flip-Flop (`FF`)** | Một ô nhớ `1` bit cập nhật đồng bộ đúng vào sườn lên (*rising edge*) của xung nhịp đồng hồ. | Giữ trạng thái giữa các chu kỳ: thanh ghi chứa `PacketField`, `HwOrderBook`, và các thanh ghi ngăn cách giữa các tầng đường ống. | Một `HwPriceLevel` (`i64` `64` bit + `u32` `32` bit = `96` bit) tốn `96` FF; cả `HwOrderBook` `8` mức hai phía (`16` mức) tốn đúng `1.536` FF — cực kỳ nhỏ trên FPGA hiện đại có hàng triệu FF! |
| **DSP Slice** | Khối nhân-cộng đúc cứng chuyên dụng trên silicon (ví dụ `27 × 18` bit hoặc `18 × 25` bit). | Tính nhân giá × khối lượng lớn (`price * quantity`), tích lũy bộ lọc tương quan (*correlation filter*), tính trọng số vi giá nhanh không tốn nhiều LUT. | Mạch `RiskCircuit::check` dùng phép nhân `64` bit bão hòa (`price * quantity`) tiêu thụ `4–9` khối DSP ghép nối thay vì đốt hàng nghìn LUT. |
| **BRAM (*Block RAM*)** | Các khối SRAM hai cổng cố định dung lượng `18 Kb` hoặc `36 Kb`. | Lưu sổ lệnh cực sâu hàng nghìn mã chứng khoán, bảng tra cứu ký hiệu, hoặc bộ đệm FIFO truyền qua lại giữa FPGA và CPU. | `HwOrderBook` chỉ giữ `8` mức nóng nên đặt thẳng trong **Flip-Flop** để đọc-so sánh mọi ô cùng lúc trong `1` chu kỳ; nếu cố nhồi `8` mức này vào BRAM, bạn chỉ đọc được `1–2` ô mỗi nhịp và đánh mất hoàn toàn sức mạnh song song! |

Chính sự khác biệt giữa lưu trong **thanh ghi (Flip-Flop)** và **bộ nhớ khối (BRAM)** hay **RAM máy chủ** dẫn tới hai nguyên tắc sắt khi đọc mã mô tả phần cứng:

- **Mỗi nhánh `if` đều tồn tại vật lý thành bộ chọn (*Multiplexer*)**: Trên CPU, một câu lệnh `if cond { branch_a() } else { branch_b() }` chỉ chạy **duy nhất một** nhánh; nhánh còn lại không tiêu tốn thời gian thực thi (trừ khi bộ dự đoán rẽ nhánh đoán sai và phải xả ống). Trên FPGA, hoàn toàn không có khái niệm "nhảy qua một đoạn mã không dùng". Trình tổng hợp phần cứng biến `if` thành một **bộ chọn 2-vào-1 (*Multiplexer — MUX*)**: cả mạch `branch_a` lẫn mạch `branch_b` đều được đúc sẵn cạnh nhau trên silicon, **cả hai cùng tiêu thụ điện năng và diện tích LUT, cả hai cùng chạy song song ở mọi xung nhịp**, và tín hiệu `cond` chỉ đóng vai trò công tắc chọn đầu ra nào đi tiếp tới thanh ghi đích! Hệ quả toán học trực tiếp là:

$$\text{Diện tích}(if) = \text{Diện tích}(A) + \text{Diện tích}(B) + \text{Diện tích}(\text{MUX})$$
$$\text{Thời gian}(if) = \max\bigl(T(A),\, T(B)\bigr) + T(\text{MUX})$$

- **Độ sâu tổ hợp (*Combinational Depth*) & Đường tới hạn (*Critical Path*) quyết định tần số tối đa**: Giữa hai hàng Flip-Flop liên tiếp, dòng điện đi qua một chuỗi các LUT và dây nối đồng. Chuỗi nối tiếp mất thời gian lâu nhất giữa bất kỳ cặp Flip-Flop nào trong toàn mạch được gọi là **đường tới hạn (*critical path*)**. Chu kỳ xung nhịp tối thiểu $T_{\text{clk}}$ bắt buộc phải lớn hơn tổng thời gian trễ tổ hợp trong LUT ($t_{\text{comb}}$), thời gian trễ trên dây dẫn định tuyến ($t_{\text{route}}$ — thường chiếm tới `60%–75%` trên chip tiến trình nhỏ!) và thời gian thiết lập giữ ổn định điện áp trước sườn lên đồng hồ ($t_{\text{setup}}$):

$$T_{\text{clk}} \ge t_{\text{comb}} + t_{\text{route}} + t_{\text{setup}} \implies f_{\max} = \frac{1}{T_{\text{clk}}}$$

Nếu trong một chu kỳ bạn nhồi quá nhiều tầng logic nối tiếp (ví dụ tìm `XOR` tuần tự của `1.024` byte hoặc chia `64` bit liên hoàn), $t_{\text{comb}}$ tăng vọt, $f_{\max}$ sụt thê thảm từ `250 MHz` (`4 ns`/chu kỳ) xuống chỉ còn `40 MHz` (`25 ns`/chu kỳ) — hoặc trình đặt–nối dây báo thất bại định thời (*timing violation*) ngay sau `45` phút biên dịch! Ngược lại, nếu giữ cây tổ hợp nông như thiết kế ở `ch79` (`NS_PER_CYCLE = 4.0` ứng với `250 MHz`), mạch vừa chạy ổn định ở nhịp `4 ns`, vừa có độ trễ tất định tuyệt đối không bao giờ trượt.

---

### 2. Tách trường Song song (`FieldExtractor`) & Cây Rút gọn Song song (`xor_tree`)

Khi đọc một gói tin thị trường cố định `PACKET_LEN = 20` byte từ mạng Ethernet:

- **Cách phần mềm CPU xử lý (tuần tự theo thời gian)**: Ở [Chương 75](./chuong_75.md), bộ giải mã CPU đọc `packet[0]` để biết loại bản tin, nạp `packet[1..5]` dịch byte ghép `symbol_id`, nạp `packet[5..13]` đảo endian thành `price`, nạp `packet[13..17]` thành `quantity`, rồi cuối cùng chạy một vòng lặp `for` cộng dồn qua `17` byte đầu để kiểm tra checksum. Các lệnh này chia sẻ ít cổng nạp/ghi và thanh ghi giới hạn của CPU, thậm chí có thể chạm ranh giới bộ nhớ không thẳng hàng (*unaligned access*).
- **Cách FPGA xử lý (song song theo không gian qua `FieldExtractor`)**: Khi khung `20` byte (`160` bit) đã nạp vào thanh ghi đầu vào hoặc bus `160` bit rộng trên tầng PHY/MAC, thao tác tách trường trong `FieldExtractor::extract` không hề cần bất kỳ cổng logic hay chu kỳ tính toán nào cho việc cắt offset! Trong phần cứng, đọc `packet[0]` chỉ là nối `8` sợi dây vật lý từ bit `[159:152]` (theo thứ tự *big-endian* đường truyền) vào thanh ghi `kind`; đồng thời nối `32` sợi dây `[151:120]` vào `symbol_id`, `64` sợi dây `[119:56]` vào `price`, `32` sợi dây `[55:24]` vào `quantity`, và `24` sợi dây `[23:0]` vào bộ kiểm chứng `expected`. **Toàn bộ bốn trường được giải mã xong đồng thời trong đúng `1` chu kỳ (`extract_cycles() == 1`)** — và mạch tốn gần như `0` LUT cho khâu cắt dây!

Thế nhưng khâu tính **tổng kiểm tra (*checksum*)** trên `17` byte đầu (`&packet[..17]`) lại bộc lộ một cạm bẫy kinh điển của người chuyển từ phần mềm sang phần cứng:

- Nếu bạn viết `xor_sequential` (`data.iter().fold(0u32, |a, &b| a ^ b as u32)`), trình tổng hợp HDL ngây thơ hoặc lập trình viên suy nghĩ tuần tự sẽ tạo ra một **chuỗi `16` cổng XOR mắc nối tiếp**: byte 0 XOR byte 1 → chờ kết quả → XOR byte 2 → chờ kết quả → ... → XOR byte 16. Độ sâu tổ hợp là $O(n)$ (`16` tầng cổng cho `17` byte, và lên tới `1.023` tầng cho gói `1.024` byte!). Chuỗi phụ thuộc dữ liệu tuyến tính này sẽ bóp nghẹt tần số xung nhịp $f_{\max}$ ngay lập tức.
- Ngược lại, như đã phân tích ở [Chương 18](./chuong_18.md) về cấu trúc đại số **Vị nhóm (*Monoid*)**, phép toán bit `XOR` ($\oplus$) vừa có **tính kết hợp (*associativity*)**: $(a \oplus b) \oplus c = a \oplus (b \oplus c)$, vừa có **phần tử đơn vị** là `0` ($a \oplus 0 = a$), lại vừa **giao hoán** ($a \oplus b = b \oplus a$). Tính chất đại số này cho phép hàm `xor_tree` trong `ch79` phá vỡ hoàn toàn chuỗi phụ thuộc tuần tự bằng **cây rút gọn song song (*reduction tree*)**: từng cặp byte liền kề được `XOR` song song với nhau ở tầng thứ nhất; nếu số phần tử ở một tầng là số lẻ (như `17` byte), phần tử dư cuối cùng được ghép với phần tử đơn vị `0` (`pair.get(1).copied().unwrap_or(0)`), nên giá trị tổng không bao giờ thay đổi. Độ sâu tổ hợp sụp đổ từ $n - 1$ xuống còn $\lceil \log_2 n \rceil$:
  - `17` byte chỉ còn $\lceil \log_2(17) \rceil = 5$ tầng cổng XOR (vì mỗi LUT-6 thực chất gộp được tới `6` đầu vào một lúc, trên FPGA thực tế cây `17` byte chỉ tốn `2–3` tầng LUT!).
  - `1.024` byte giảm từ `1.024` bước nối tiếp xuống vỏn vẹn **`10` tầng** (`xor_tree_depth(1024) == 10`)!

> **Ghi chú kỹ thuật về trường kiểm tra `3` byte**: Trong `ch79`, bố cục `20` byte dành `3` byte cuối (`packet[17..20]`) cho trường tổng kiểm tra nhưng `xor_tree(&packet[..17])` cho ra giá trị `8` bit (`0..=255`), nên hai byte cao của trường `3` byte luôn mang giá trị `0` và được che bằng `& 0x00FF_FFFF` trước khi đối chiếu với `u32::from_be_bytes([0, packet[17], packet[18], packet[19]])`. Điều này giúp giữ cố định khung `20` byte để minh họa thuần túy cơ chế cây rút gọn mà không kéo theo đa thức CRC dài dòng; trong giao thức sàn giao dịch thật (như ITCH/OUCH hay Ethernet FCS), toàn bộ `3–4` byte đó dùng mạch **CRC-32 song song** mở rộng tuyến tính trên trường hữu hạn $\text{GF}(2)$, vốn cũng được tổng hợp thành một cây cổng XOR cố định tính xong trong đúng `1` chu kỳ xung nhịp!

```text
DẤU VẾT BỘ NHỚ, DÂY NỐI SONG SONG & CÂY XOR TRONG `FieldExtractor` (`1` CHU KỲ = `4 ns` @ `250 MHz`)
──────────────────────────────────────────────────────────────────────────────────────────────────

  KHUNG DỮ LIỆU VÀO `packet: [u8; 20]` (160 bit trên bus đầu vào — thứ tự Big-Endian):
  Offset:   0    1  2  3  4    5  6  7  8  9 10 11 12   13 14 15 16   17 18 19
          ┌────┬─────────────┬─────────────────────────┬─────────────┬──────────┐
  Byte:   │'A' │  symbol_id  │          price          │  quantity   │ checksum │  (20 bytes)
          └─┬──┴──────┬──────┴────────────┬────────────┴──────┬──────┴────┬─────┘
            │         │                   │                   │           │
     ┌──────┴─────────┴───────────────────┴───────────────────┴───────────┴──────┐
     │  [1] TÁCH TRƯỜNG SONG SONG (CHỈ LÀ NỐI DÂY VẬT LÝ — 0 TẦNG LUT!)          │
     │      Tất cả thanh ghi đích nhận giá trị ĐỒNG THỜI tại sườn lên Clock C1:  │
     │      kind = 0x41 ('A') │ symbol = 7 │ price = 8450 │ qty = 100            │
     └───────────────────────────────────────────────────────────────────────────┘
                                          ▲
     ┌─────────────────────────────────────┴──────────────────────────────────────┐
     │  [2] CÂY RÚT GỌN XOR (`xor_tree` trên 17 byte đầu: độ sâu ⌈log2(17)⌉ = 5)  │
     │                                                                            │
     │  Tầng 0 (17B): [b0 b1] [b2 b3] ... [b14 b15] [b16 ⊕ 0]  (9 cặp song song)  │
     │  Tầng 1 (9):    [x0 x1] [x2 x3] [x4 x5] [x6 x7] [x8 ⊕ 0]                   │
     │  Tầng 2 (5):    [y0 y1] [y2 y3] [y4 ⊕ 0]                                   │
     │  Tầng 3 (3):    [z0 z1] [z2 ⊕ 0]                                           │
     │  Tầng 4 (2):    [w0 ⊕ w1] ──► `checksum` == `expected` ? → chốt `is_valid` │
     └────────────────────────────────────────────────────────────────────────────┘
  ► Bất biến: Độ sâu cây = 5 << 16 bước tuần tự; mọi trường hợp đều xong trong ĐÚNG 1 chu kỳ!
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng hiểu biết về phép chuyển đổi `if` sang bộ chọn, cây rút gọn và chi phí tổ hợp trên FPGA qua ba câu hỏi sau:

1. Giả sử một mạch `if` trong mô tả phần cứng chọn giữa nhánh A (diện tích `120` LUT, trễ tổ hợp `1,8 ns`) và nhánh B (diện tích `300` LUT, trễ tổ hợp `2,9 ns`), đi qua bộ chọn MUX tốn `32` LUT và `0,4 ns`. Tổng diện tích và thời gian trễ của mạch là bao nhiêu? Nếu trên dữ liệu thực tế nhánh A được chọn `99,9%` số lần thì diện tích và thời gian trễ có giảm đi chút nào không?
2. Sử dụng công thức $\lceil \log_2(n) \rceil$ trong `xor_tree_depth(n)`: cần tối thiểu bao nhiêu tầng cây nhị phân để tính `XOR` cho gói tin `64` byte và gói tin `65` byte? Tại sao thêm đúng `1` byte từ `64` lên `65` lại làm độ sâu tăng thêm `1` tầng?
3. Nếu một kỹ sư đổi phép `XOR` trong `xor_tree` thành phép trừ (`a - b`) để làm hàm băm kiểm tra gói tin theo cặp cây, kết quả của hàm cây có còn khớp với cách duyệt tuần tự `fold(0, |a, b| a - b)` không? Vì sao?

- **Phân tích**:
  1. Diện tích bắt buộc phải đúc cả hai nhánh cùng bộ chọn: $120 + 300 + 32 = 452$ LUT. Thời gian hoàn thành phụ thuộc vào nhánh chậm hơn cộng MUX: $\max(1{,}8,\, 2{,}9) + 0{,}4 = 3{,}3\text{ ns}$. Dù nhánh A được chọn `99,9%` số lần trong ngày, trên FPGA **cả diện tích lẫn thời gian trễ hoàn toàn không thay đổi** vì mạch B vẫn tồn tại vật lý và vẫn phải chờ đủ `2,9 ns` trước khi MUX chốt kết quả hợp lệ!
  2. Với $n = 64$: $\lceil \log_2(64) \rceil = 6$ tầng (`64 → 32 → 16 → 8 → 4 → 2 → 1`). Khi tăng lên $n = 65$: một cây nhị phân `6` tầng chỉ chứa tối đa $2^6 = 64$ lá, nên lá thứ `65` buộc phải mở rộng thêm một tầng thứ `7` ($\lceil \log_2(65) \rceil = 7$, tức `65 → 33 → 17 → 9 → 5 → 3 → 2 → 1`). Bài học thực tế cho thiết kế phần cứng: biên kích thước theo **lũy thừa của 2** (`8, 16, 32, 64`) là các điểm gãy tự nhiên của chiều sâu cây logic.
  3. **Không khớp!** Phép trừ **không có tính kết hợp** ($(a - b) - c \ne a - (b - c)$). Ví dụ với `[10, 4, 2]`: tuần tự cho `(10 - 4) - 2 = 4`, còn gộp cặp cây cho `(10 - 4) - (2 - 0) = 4`, nhưng với `[10, 4, 2, 1]`: tuần tự là `((10 - 4) - 2) - 1 = 3`, còn cây cho `(10 - 4) - (2 - 1) = 5`! Điều kiện toán học tiên quyết để chuyển một vòng lặp tuần tự trên CPU thành cây rút gọn song song trên FPGA hoặc GPU là phép toán gộp phải thỏa mãn **tính kết hợp (Nửa nhóm / Vị nhóm — *Semigroup / Monoid*)**.

</details>

---

### 3. Sổ lệnh Nông trong Thanh ghi (`HwOrderBook`) & Mạng So sánh Song song

Trong hệ thống phần mềm HFT ở [Chương 69](./chuong_69.md) và [Chương 74](./chuong_74.md), sổ lệnh L2/L3 thường dùng cấu trúc `BTreeMap<Price, Level>` hoặc bảng băm kết hợp danh sách liên kết. Mô hình đó giữ được hàng nghìn mức giá sâu hun hút, nhưng mỗi lần tìm kiếm hay cập nhật phải trả giá bằng **nhiều bước rượt con trỏ nối tiếp $O(\log N)$** và nguy cơ **trượt cache L1/L2** xuống RAM (`80–100 ns`).

Trên FPGA, chúng ta đảo ngược bài toán từ góc nhìn giao dịch thực chiến: gần như toàn bộ tín hiệu giao dịch tần suất cao (chênh lệch *spread*, vi giá *micro-price*, mất cân bằng sổ lệnh *order book imbalance*) chỉ quan tâm tới **vài mức giá tốt nhất sát đỉnh thị trường** (`5–16` mức đầu tiên mỗi phía). Phần đuôi hàng trăm mức giá sâu phía dưới ít khi ảnh hưởng tới phản xạ nanosecond, và hoàn toàn có thể để CPU theo dõi riêng. Do đó, `HwOrderBook` trong `ch79` sử dụng triết lý **"nông nhưng nhanh"** với kích thước cố định tại thời điểm biên dịch:

```text
pub const HW_LEVELS: usize = 8;
```

Toàn bộ sổ lệnh nằm hoàn toàn trong các thanh ghi Flip-Flop tĩnh (`bids: [HwPriceLevel; 8]` và `asks: [HwPriceLevel; 8]`), mỗi `HwPriceLevel` chứa `price: i64` (`64` bit) và `quantity: u32` (`32` bit) — tổng cộng đúng $16 \times 96 = 1.536$ Flip-Flop. Không có `Vec`, không có con trỏ Heap, không có `malloc`, và vì đặt trong thanh ghi Flip-Flop nên **toàn bộ `8` ô của một phía đều lộ dây đầu ra song song cho mạch tổ hợp đọc cùng một lúc**!

Hãy theo dõi hai thao tác cốt lõi diễn ra trên `HwOrderBook` dưới góc nhìn mạch song song:

1. **Tìm giá tốt nhất (`best_bid`, `best_ask`) bằng cây so sánh độ sâu $\log_2(8) = 3$**:
   - Trong Rust mô phỏng, ta viết `.iter().filter(|m| m.quantity > 0).max_by_key(|m| m.price)`. Trên CPU, bộ lặp này thực hiện `7` phép so sánh tuần tự (nếu không tách nhánh).
   - Trên FPGA, `8` mức giá nối thẳng vào **cây bộ chọn cực trị `3` tầng** (`HwOrderBook::comparator_depth() == 3`): tầng 1 ghép `4` cặp (`0` vs `1`, `2` vs `3`, `4` vs `5`, `6` vs `7`) chạy đồng thời; tầng 2 ghép `2` cặp thắng cuộc; tầng 3 chọn mức thắng chung cuộc. Những ô có `quantity == 0` bị gán cờ `valid = 0` nên tự động thua mọi ô hợp lệ (`quantity > 0`). Toàn bộ quá trình tìm `best_bid`, `best_ask` và tính `spread` hoàn tất trong **duy nhất `1` chu kỳ (`4 ns`)**!
2. **Cập nhật sổ lệnh song song (`HwOrderBook::update`) kiểu bộ nhớ định địa chỉ theo nội dung (CAM)**:
   - Khác với `BTreeMap` phải giữ mảng luôn được sắp xếp (dẫn tới chi phí dịch chuyển phần tử $O(N)$ khi chèn vào giữa), `HwOrderBook` cho phép **`8` ô nằm ở vị trí bất kỳ**! Nhờ đó, không bao giờ phải dịch chuyển mảng khi chèn hoặc xóa một mức giá.
   - Khi nhận bản tin cập nhật `(is_buy, price, quantity)`, cả `8` ô của phía tương ứng **cùng lúc so sánh `m.price == price && m.quantity > 0`** để kiểm tra mức giá đã tồn tại hay chưa:
     - **Trường hợp 1 (Khớp mức đang tồn tại)**: Ghi đè ngay `m.quantity = quantity`. Nếu `quantity == 0` (lệnh hủy hết khối lượng ở mức giá đó), mạch đặt đồng thời **`m.price = 0`** để xóa sạch mức giá, ngăn hiện tượng **mức giá ma (*ghost level*)** bị kẹt lại hoặc khớp nhầm nếu giá bằng `0` sau này, đồng thời giải phóng ô trống đó cho lần cập nhật kế tiếp.
     - **Trường hợp 2 (Chưa có mức này và `quantity == 0`)**: Bỏ qua tức thì (`return`), không chiếm ô trống vô ích.
     - **Trường hợp 3 (Có ô trống `quantity == 0`)**: Bộ mã hóa ưu tiên chọn ô trống đầu tiên để nạp `{ price, quantity }` vào.
     - **Trường hợp 4 (Sổ đã đầy cả `8` ô)**: Cây so sánh `3` tầng tìm ra **mức tệ nhất hiện tại** (`min_by_key(price)` cho bên mua `bids`, `max_by_key(price)` cho bên bán `asks`). Nếu mức giá mới **tốt hơn** mức tệ nhất đó (`price > worst.price` với bid, hoặc `price < worst.price` với ask), mức tệ nhất lập tức bị đẩy ra nhường chỗ cho mức mới; ngược lại, mức giá xa đỉnh thị trường bị loại bỏ để bảo toàn `8` mức tinh hoa nhất!

```text
BỐ CỤC THANH GHI FPGA & CÂY SO SÁNH 3 TẦNG TRONG `HwOrderBook` (`HW_LEVELS = 8`)
──────────────────────────────────────────────────────────────────────────────────────────────────

  THANH GHI BÊN MUA (`bids: [HwPriceLevel; 8]` = 8 × 96 bit = 768 Flip-Flop — KHÔNG CẦN SẮP XẾP):
  ┌───────────────────────────────────────────────────────────────────────────────────────────────────────┐
  │ Ô 0        │ Ô 1        │ Ô 2        │ Ô 3        │ Ô 4        │ Ô 5        │ Ô 6        │ Ô 7        │
  │ px: 8380   │ px: 8400   │ px: 8390   │ px: 8360   │ px: 8375   │ px: 8350   │ px: 8395   │ px: 8370   │
  │ qty: 100   │ qty: 500   │ qty: 300   │ qty: 200   │ qty: 150   │ qty: 400   │ qty: 250   │ qty: 120   │
  └─────┬──────┴─────┬──────┴─────┬──────┴─────┬──────┴─────┬──────┴─────┬──────┴─────┬──────┴─────┬──────┘
        │            │            │            │            │            │            │            │
        └─────┬──────┘            └─────┬──────┘            └─────┬──────┘            └─────┬──────┘
              ▼                         ▼                         ▼                         ▼
        [Tầng 1: MAX]             [Tầng 1: MAX]             [Tầng 1: MAX]             [Tầng 1: MAX]
         (8400, 500)               (8390, 300)               (8375, 150)               (8395, 250)
              │                         │                         │                         │
              └───────────┬─────────────┘                         └───────────┬─────────────┘
                          ▼                                                   ▼
                    [Tầng 2: MAX]                                       [Tầng 2: MAX]
                     (8400, 500)                                         (8395, 250)
                          │                                                   │
                          └─────────────────────────┬─────────────────────────┘
                                                    ▼
                                              [Tầng 3: MAX] ──► `best_bid()` = (8400, 500) [Độ sâu = 3]

  ► ĐỒNG THỜI KHI GỌI `update(is_buy=true, price=8405, qty=100)` LÚC CẢ 8 Ô ĐẦY:
    - Cả 8 bộ so sánh kiểm tra `m.price == 8405` SONG SONG → không trùng.
    - Không có ô nào `qty == 0`. Cây MIN tìm `worst` = Ô 5 (`px: 8350`).
    - Vì `8405 > 8350`: ghi đè trực tiếp Ô 5 = `(8405, 100)`! Không dịch chuyển mảng!
```

Chú ý ranh giới tổng hợp rất thực tế: tại sao `HW_LEVELS` thường dừng ở mức `8`, `16` hoặc tối đa `32` trong một chu kỳ? Vì độ sâu cây tăng theo $\log_2(\text{HW\_LEVELS})$ nhưng số lượng bộ so sánh song song tăng tuyến tính theo `HW_LEVELS` và **độ phức tạp dây nối tăng nhanh hơn tuyến tính**. Nếu bạn tăng lên `256` mức trong thanh ghi, bạn cần `24.576` Flip-Flop cho mỗi mã chứng khoán, cây so sánh sâu `8` tầng không kịp chạy xong trong `4 ns` ở `250 MHz`, và mạng dây nối dày đặc sẽ làm pha *Place & Route* sụp đổ ngay lập tức.

---

### 4. Mạch Kiểm tra Rủi ro Thời gian Hằng số (`RiskCircuit`, `RejectFlags`) & Số học Bão hòa

Trong [Chương 77](./chuong_77.md), cổng kiểm tra rủi ro phần mềm thường được thiết kế tuần tự:

```rust,ignore
// ❌ Mô hình phần mềm có rẽ nhánh sớm: thời gian thay đổi & che lỗi sau
if quantity <= 0 { return Err(RejectReason::InvalidQty); }
if price <= 0 { return Err(RejectReason::InvalidPrice); }
if price * quantity > max_value { return Err(RejectReason::ExceedValue); }
```

Cách viết này mang ba nhược điểm chí mạng khi đặt vào hệ thống độ trễ cực thấp:

1. **Dao động độ trễ (*Jitter*) & Phạt dự đoán rẽ nhánh**: Một lệnh hợp lệ phải chạy qua tất cả các câu lệnh `if`; một lệnh lỗi ở điều kiện đầu tiên lại thoát sớm ngay lập tức. Khi dự đoán rẽ nhánh CPU quen với luồng `99,99%` lệnh hợp lệ rồi bất ngờ gặp một lệnh bị chặn, CPU phải xả toàn bộ đường ống lệnh mất `15–20` chu kỳ.
2. **Điểm mù che khuất vi phạm**: Nếu một chiến lược bị lỗi gửi đi một lệnh vừa `price = 0`, vừa `quantity = -1`, vừa kích hoạt trong khi `kill_switch == true`, hàm phần mềm chỉ báo về lỗi đầu tiên (`InvalidQty`). Kỹ sư vận hành sửa lỗi số lượng xong đưa lên lại mới phát hiện giá bằng `0`, rồi mới thấy công tắc ngắt đang bật!
3. **Kênh phụ thời gian (*Timing Side-Channel*)**: Trong môi trường đa bên hoặc mật mã học, việc một hàm trả về nhanh hơn khi chạm ngưỡng từ chối sớm làm rò rỉ thông tin về giá trị hạn mức nội bộ (`max_value`, `max_position`) dựa vào độ trễ phản hồi.

`RiskCircuit` và `RejectFlags` trong `ch79` thể hiện hoàn hảo triết lý thiết kế phần cứng tổ hợp: **loại bỏ hoàn toàn rẽ nhánh sớm và đánh giá song song mọi luật trong cùng một nhịp đồng hồ**. Hãy xem cách `RiskCircuit::check` hoạt động:

- **5 nhánh đánh giá độc lập chạy song song tuyệt đối**:
  1. `invalid_quantity`: `quantity <= 0`
  2. `invalid_price`: `price <= 0`
  3. `exceed_value`: `price.saturating_mul(quantity) > self.max_value`
  4. `exceed_position`: `self.position.saturating_add(sign.saturating_mul(quantity)).saturating_abs() > self.max_position` (với `sign = 1` cho mua và `-1` cho bán)
  5. `kill_switch`: `self.kill_switch`
- **Tổng hợp bằng cổng `OR` nhiều đầu vào (`RejectFlags::is_blocked`)**: Mọi lá cờ boolean đi vào một cây cổng `OR` (với `5` cờ, độ sâu cây là $\lceil \log_2 5 \rceil = 3$ cổng logic `2` đầu vào — thực tế nằm trọn trong **duy nhất `1` tầng LUT-6** trên FPGA!). Do đó:
  - Dù có `0` cờ bật (lệnh hợp lệ) hay `5` cờ bật cùng lúc (`count_raised() == 5`), thời gian chạy luôn cố định là **đúng `1` chu kỳ (`check_cycles() == 1`, tương đương `4 ns`)**.
  - Cả `5` vi phạm đều được báo cáo đồng thời trong cấu trúc bit của `RejectFlags`, xóa sạch tình trạng lỗi trước che lỗi sau.
- **Kỷ luật số học bão hòa (`saturating_*`) — Cái bẫy tràn số nguyên có dấu trong phần cứng**: Tại sao `RiskCircuit::check` tuyệt đối không dùng phép nhân `*`, cộng `+` hay `.abs()` thông thường? Trong phần cứng số (cũng như chế độ release của Rust dùng bù 2 *two's complement* từ [Chương 03](./chuong_03.md)), nếu `price = i64::MAX` và `quantity = 2` (lỗi dữ liệu hoặc tấn công tràn số), phép nhân thông thường `price * quantity` sẽ bị **tràn bọc vòng (*wrapping overflow*)** thành số âm `-2`! Một số âm `-2` tất nhiên nhỏ hơn `self.max_value` (`1_000_000`), dẫn tới **cổng rủi ro lọt lưới một lệnh giá trị khổng lồ vì phép nhân bị tràn về số âm**! Tương tự, `i64::MIN.abs()` trong Rust gây `panic` (hoặc bọc vòng lại thành chính `i64::MIN` âm ở chế độ release!). Bằng cách dùng **`saturating_mul`**, **`saturating_add`** và **`saturating_abs`**, mọi phép tính vượt biên đều tự động kẹp về `i64::MAX` hoặc `i64::MIN`, bảo đảm điều kiện `> self.max_value` và `> self.max_position` **luôn luôn bật cờ chặn chính xác (`exceed_value == true`)** trên mọi đầu vào cực trị mà không bao giờ panic hay lọt lưới.

```text
LUỒNG DỮ LIỆU SONG SONG HẰNG THỜI GIAN CỦA `RiskCircuit::check` (`1` CHU KỲ = `4 ns`, 0 NHÁNH SỚM)
──────────────────────────────────────────────────────────────────────────────────────────────────

  Đầu vào đồng thời: `is_buy`, `price`, `quantity` + Thanh ghi nội bộ (`max_value`, `max_position`, `position`, `kill_switch`)
         │
         ├───► [So sánh 1: quantity <= 0] ──────────────────────────────────────────► invalid_quantity ─┐
         │                                                                                              │
         ├───► [So sánh 2: price <= 0] ─────────────────────────────────────────────► invalid_price ────┤
         │                                                                                              │
         ├───► [DSP Nhân Bão hòa: price.saturating_mul(quantity) > max_value] ──────► exceed_value ─────┼──► [1 LUT-6 OR] ──► `is_blocked()`
         │                                                                                              │
         ├───► [Cộng & Trị tuyệt đối Bão hòa: |pos ± qty| > max_position] ──────────► exceed_position ──┤
         │                                                                                              │
         └───► [Dây thẳng từ Flip-Flop: kill_switch] ───────────────────────────────► kill_switch ──────┘

  ► Đối chiếu 2 trường hợp:
    • Lệnh hợp lệ `(8_400, 100)`     : cả 5 nhánh tính xong cùng lúc → `0` cờ bật → `is_blocked = false` (ĐÚNG 1 chu kỳ)
    • Lệnh đa lỗi `(0, -1)` + kill   : cả 5 nhánh tính xong cùng lúc → nhiều cờ bật → `is_blocked = true` (ĐÚNG 1 chu kỳ)
    • Lệnh cực trị `(i64::MAX, i64::MAX)`: `saturating_mul` kẹp tại `i64::MAX` > `max_value` → BỊ CHẶN SẠCH!
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm tra ba tình huống góc cạnh trong thiết kế `HwOrderBook` và `RiskCircuit`:

1. Trong `HwOrderBook::update`, khi nhận lệnh cập nhật có `quantity == 0` cho một mức giá đang tồn tại trong sổ, mã nguồn thực hiện `m.quantity = 0; m.price = 0;`. Nếu bạn quên dòng `m.price = 0;` thì điều gì có thể sai lệch (dù `best_bid` và `best_ask` vẫn lọc `m.quantity > 0`)?
2. Giả sử `HwOrderBook` đang giữ đủ `8` mức giá mua (`8_000..=8_007`, mỗi mức `qty = 100`). Nếu có một gói tin cập nhật mức giá mua `8_003` với khối lượng mới `250` (thay vì thêm mức mới), sổ lệnh có bị loại nhầm mức `8_000` không? Thứ tự kiểm tra trong `update()` đảm bảo điều gì?
3. Giả sử trong `RiskCircuit` hiện có `position = -400` (đang bán khống `400` hợp đồng) và `max_position = 500`. Nếu nhận lệnh MUA `is_buy = true, quantity = 900`, `exceed_position` trả về `true` hay `false`? Còn nếu nhận lệnh BÁN `is_buy = false, quantity = 150` thì sao?

- **Phân tích**:
  1. Nếu chỉ gán `m.quantity = 0` mà giữ lại `m.price` cũ: thứ nhất, về mặt kiểm tra và gỡ lỗi phần cứng, thanh ghi vẫn mang giá trị cũ gây nhiễu khi chụp ảnh trạng thái (*ILA trace*); thứ hai, nếu một nhánh logic khác hoặc phiên bản nâng cấp so sánh `m.price == price` trước khi kiểm tra `m.quantity > 0`, nó có thể khớp nhầm với ô đã xóa; thứ ba, trường hợp cực biên khi `update` đầy mảng kiểm tra `min_by_key(m.price)` dù chỉ chạy khi không có ô `qty == 0`, việc đặt lại toàn bộ thanh ghi về trạng thái mặc định `0` giúp thanh ghi sạch tuyệt đối và tiết kiệm công suất chuyển mạch (*toggle rate*) trên CMOS.
  2. **Không bị loại nhầm!** Nhánh đầu tiên của `update()` kiểm tra `side_levels.iter_mut().find(|m| m.price == price && m.quantity > 0)` chạy **trước** nhánh tìm ô trống và nhánh đẩy mức tệ nhất. Vì `8_003` đã tồn tại với `quantity > 0`, khối lượng được cập nhật tại chỗ từ `100` lên `250` mà không làm trùng mức giá hay đẩy bất kỳ mức nào trong `8` mức hiện có ra ngoài (`levels_in_use(true)` vẫn đúng bằng `8`).
  3. Với lệnh MUA `quantity = 900`: vị thế sau lệnh là `-400 + (+1) * 900 = +500`. Trị tuyệt đối $\lvert +500 \rvert = 500 \le 500$ (`max_position`), nên **`exceed_position == false`** (lệnh mua thực chất đang đóng vị thế bán khống và đảo chiều vừa chạm trần dương `500`, hoàn toàn hợp lệ!). Ngược lại, với lệnh BÁN `quantity = 150`: vị thế sau lệnh là `-400 + (-1) * 150 = -550`. Trị tuyệt đối $\lvert -550 \rvert = 550 > 500$, nên **`exceed_position == true`** (bị chặn vì đẩy rủi ro chiều bán vượt hạn mức). Đây là lý do bắt buộc phải tính vị thế có dấu cộng dồn rồi mới lấy `.saturating_abs()`!

</details>

---

### 5. Đường ống *Tick-to-Trade* (`HwPipeline`), Độ trễ vs Thông lượng (*II*) & Định luật Amdahl

Sai lầm phổ biến nhất của kỹ sư phần mềm khi thiết kế phần cứng là **đánh đồng độ trễ (*latency*) với thông lượng (*throughput*)**. Trong một dây chuyền xử lý gồm $k$ tầng tuần tự nối với nhau qua các hàng Flip-Flop, mỗi tầng tiêu tốn $c_i$ chu kỳ xung nhịp:

- **Độ trễ (*Latency* — $L$)**: Tổng số chu kỳ từ khi byte đầu tiên của gói tin thị trường chạm vào tầng `1` cho đến khi gói lệnh giao dịch rời khỏi tầng cuối cùng $k$:

$$L = \sum_{i=1}^{k} c_i \quad\text{(chu kỳ)}, \qquad T_{\text{latency}} = L \times \text{NS\_PER\_CYCLE}$$

- **Khoảng khởi phát (*Initiation Interval* — $\text{II}$) & Thông lượng**: Khi đường ống đã lấp đầy các gói tin nối đuôi nhau, tốc độ nhả gói mới ra khỏi đầu ra không bị quyết định bởi tổng $\sum c_i$, mà bị quyết định bởi **tầng chậm nhất** trong dây chuyền:

$$\text{II} = \max_{1 \le i \le k} c_i \quad\text{(chu kỳ)}, \qquad \text{Thông lượng} = \frac{10^9}{\text{II} \times \text{NS\_PER\_CYCLE}} \quad\text{(gói/giây)}$$

- **Tổng thời gian xử lý $n$ gói tin ($n \ge 1$)**:
  - Không có đường ống (gói sau phải chờ gói trước ra khỏi toàn bộ hệ thống): $T_{\text{no\_pipe}}(n) = n \cdot L$.
  - Có đường ống (gói đầu đi hết mất $L$, mỗi gói trong $n - 1$ gói tiếp theo ra sau đúng $\text{II}$ chu kỳ): $T_{\text{pipe}}(n) = L + (n - 1)\cdot \text{II}$.

Áp dụng trực tiếp lên cấu hình `HwPipeline::typical()` ở `250 MHz` (`4 ns`/chu kỳ) trong `code/ch79/src/main.rs`:

| Tầng đường ống (`PipelineStage`) | Số chu kỳ (`cycles`) | Thời gian (`ns`) | Bản chất phần cứng |
|---|---:|---:|---|
| 1. `MAC/PHY nhận khung` | `3` | `12 ns` | Bộ thu phát tốc độ cao SerDes + giải mã khung Ethernet 10G/25G cứng. |
| 2. `Tách trường song song` | `1` | `4 ns` | Nối dây trực tiếp 20 byte + cây kiểm tra `XOR` độ sâu 5. |
| 3. `Cập nhật sổ lệnh` | `1` | `4 ns` | So sánh nội dung song song trên `8` mức giá thanh ghi + cập nhật. |
| 4. `Tính tín hiệu` | `2` | `8 ns` | Cây tìm cực trị `best_bid`/`best_ask`, tính chênh lệch và ngưỡng tín hiệu. |
| 5. `Kiểm tra rủi ro` | `1` | `4 ns` | `5` điều kiện rủi ro chạy song song + cổng `OR` hợp nhất `RejectFlags`. |
| 6. `Dựng gói lệnh` | `2` | `8 ns` | Điền trường gói lệnh chuẩn sàn + tính checksum / CRC khung xuất. |
| 7. `MAC/PHY phát khung` | `3` | `12 ns` | Đóng khung Ethernet TX và phát xung quang ra dây cáp. |
| **Tổng cộng (*Tick-to-Trade*)** | **`13` chu kỳ** | **`52 ns`** | **$\text{II} = 3$ chu kỳ (`12 ns`) $\implies 83{,}33$ triệu gói/giây!** |

Hãy quan sát phép so sánh gây sốc khi đưa `1.000` gói tin đi qua `HwPipeline::typical()`:
- Không đường ống: $1.000 \times 13 = 13.000$ chu kỳ (`52.000 ns`).
- Có đường ống: $13 + 999 \times 3 = 3.010$ chu kỳ (`12.040 ns`) — **thông lượng cao hơn `4,32` lần**, nhưng **độ trễ của từng gói riêng lẻ vẫn giữ nguyên ở `13` chu kỳ (`52 ns`)**!
- Đối chiếu với ngân sách phần mềm ở [Chương 74](./chuong_74.md): `52 ns` nhanh hơn **`65,4` lần** so với bản POSIX tiêu chuẩn (`3.400 ns`) và nhanh hơn **`15,5` lần** so với bản *kernel bypass* (`~805 ns`).

Vì sao **HFT cố tình giữ đường ống nông (`5–13` chu kỳ ở `200–250 MHz`) thay vì chia thành `30` tầng chạy ở `500+ MHz`** như trong viễn thông hay chip đồ họa GPU? Có ba lý do vật lý khắc nghiệt:
1. **Chi phí chốt Flip-Flop ở mỗi ranh tầng**: Mỗi lần bạn chèn thêm một hàng Flip-Flop để cắt đôi một đường tổ hợp, bạn mất thêm một khoảng thời gian cố định cho $t_{\text{clk-to-Q}} + t_{\text{setup}}$ (thường `0,4–0,8 ns` mỗi tầng) không hề làm ra tính toán hữu ích nào!
2. **Phần dư lượng tử hóa xung nhịp (*Clock Quantization Overhead*)**: Nếu một tầng logic thực tế chỉ mất `2,2 ns` và tầng tiếp theo mất `2,1 ns`, gộp cả hai vào `1` chu kỳ `4,5 ns` (`~222 MHz`) giúp đi qua trong **đúng `4,5 ns`**; ngược lại nếu tách thành `2` chu kỳ `2,5 ns` (`400 MHz`), tổng thời gian lại phình thành $2 \times 2,5 = 5,0\text{ ns}$ — xung nhịp cao hơn nhưng **độ trễ *tick-to-trade* lại chậm đi**!
3. **Kỹ thuật *Cut-Through Streaming* (xử lý cắt ngang từng từ `64` bit)**: Trong thực tế HFT tối thượng, mạch thậm chí không chờ nhận hết toàn bộ khung Ethernet mới bắt đầu tách trường (`store-and-forward`), mà tách trường ngay khi `64` bit đầu tiên vừa ra khỏi tầng PHY (*cut-through*) — đẩy độ trễ từ cổng mạng tới cổng mạng xuống mức `~20–50 ns` như số liệu công nghiệp thực tế.

```text
DẤU VẾT THỰC THI ĐƯỜNG ỐNG THEO CHU KỲ XUNG NHỊP (`HwPipeline::typical()`, `4 ns` / CHU KỲ @ `250 MHz`)
──────────────────────────────────────────────────────────────────────────────────────────────────

Chu kỳ:  C1   C2   C3   C4   C5   C6   C7   C8   C9   C10  C11  C12  C13  C14  C15  C16  C17  C18  C19
         ├───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┼───┤
Pkt #1: [RX1 RX2 RX3][EX ][OB ][SG1 SG2][RK ][PK1 PK2][TX1 TX2 TX3] ──► Ra dây tại cuối C13 (52 ns!)
Pkt #2:              [RX1 RX2 RX3][EX ][OB ][SG1 SG2][RK ][PK1 PK2][TX1 TX2 TX3] ──► Ra sau +3 nhịp (C16)
Pkt #3:                           [RX1 RX2 RX3][EX ][OB ][SG1 SG2][RK ][PK1 PK2][TX1 TX2 TX3] ──► (C19)
                      ▲                                                 ▲             ▲
                      └─ Pkt#2 vào ngay khi RX rảnh (II = 3 chu kỳ!)    └─ +12 ns     └─ +12 ns

  Chú thích tầng: RX=MAC/PHY nhận (3) · EX=Tách trường (1) · OB=Sổ lệnh (1) · SG=Tín hiệu (2)
                  RK=Rủi ro (1) · PK=Dựng gói (2) · TX=MAC/PHY phát (3).
  ► Kết luận sống còn:
    - Độ trễ của MỌI gói tin: 13 chu kỳ = 52 ns (không đổi dù đường ống rỗng hay đầy!).
    - Thông lượng tối đa    : 1 gói mỗi II = 3 chu kỳ = 12 ns → 83,33 triệu gói/giây!
```

---

### 6. Kiến trúc Lai FPGA + CPU (`assign_unit`) & Cầu nối thực chiến Hardcaml / RHDL

Nếu FPGA nhanh gấp `15–65` lần CPU và miễn nhiễm với dao động độ trễ, câu hỏi tự nhiên nhất là: **tại sao các định chế như Jane Street hay Jump Trading không vứt bỏ toàn bộ máy chủ Rust/C++ để chạy `100%` trên FPGA?**

Câu trả lời nằm ở **tốc độ lặp lại kỹ thuật (*iteration velocity*)** và **ranh giới tài nguyên silicon**:

1. **Chu kỳ biên dịch hàng chục phút đến hàng giờ**: Một thay đổi một dòng logic nhỏ trên mã Rust CPU mất vài giây để biên dịch lại và kiểm chứng; cùng thay đổi đó trên FPGA phải chạy lại toàn bộ chuỗi *Synthesis → Place & Route → Timing Closure → Bitstream* mất **từ `30` phút tới nhiều giờ đồng hồ**. Nếu một chiến lược giao dịch cần tinh chỉnh tham số hoặc thử nghiệm giả thuyết định lượng mới `200` lần mỗi năm (`Feature { change_frequency: 200, on_hot_path: true }`), việc đặt chiến lược đó cứng trong logic tổng hợp FPGA sẽ bóp nghẹt năng suất nghiên cứu — *"một chiến lược không thử nghiệm được là chiến lược chết, dù nó nhanh tới đâu"*.
2. **Giới hạn phép tính dấu phẩy động, bộ nhớ lớn & giao thức trạng thái phức tạp**: FPGA rất kém tối ưu cho đại số tuyến tính ma trận dấu phẩy động `f64` cỡ lớn, học máy sâu, quản lý hàng nghìn kết nối TCP có cửa sổ trượt phức tạp, hay lưu lịch sử nhật ký kiểm toán hàng terabyte.

Vì vậy, hàm `assign_unit(c: &Feature) -> ExecutionUnit` trong `ch79` đúc kết đúng quy tắc kiến trúc của mọi sàn giao dịch tần suất cao hiện đại:

```text
if c.on_hot_path && c.change_frequency <= 4 { Hardware } else { Software }
```

- **Đưa xuống FPGA (`Hardware`)**: Chỉ những thành phần **vừa nằm trên đường nóng (`on_hot_path == true`), vừa cực kỳ ổn định (`change_frequency <= 4` lần/năm)** — ví dụ: lớp nhận/phát `MAC/PHY`, `Tách gói tin` chuẩn giao thức sàn (`ITCH`/`OUCH`), `Cập nhật sổ lệnh` nông, bộ kích hoạt ngưỡng đơn giản, và lớp `Kiểm tra rủi ro cứng` bắt buộc theo luật pháp tài chính.
- **Giữ trên CPU (`Software`)**: Toàn bộ **`Logic chiến lược`** (`200` lần/năm), **`Hiệu chỉnh tham số`** (`500` lần/năm) kể cả khi nằm ngay trên đường nóng, cùng các tác vụ đường lạnh như **`Báo cáo cuối ngày`**, ghi nhật ký kiểm toán, giám sát và phục hồi phiên.
- **Cách phối hợp lai thực tế (FPGA + Host Rust)**: Trên thực tế, FPGA hoạt động như một **bộ tiền xử lý và bệ phóng phản xạ tốc độ ánh sáng** gắn cạnh CPU qua bus PCIe. CPU chạy các mô hình định lượng phức tạp bằng Rust/C++, liên tục tính ra các ngưỡng giá mục tiêu mới hoặc bảng hệ số rủi ro rồi **nạp nóng xuống các thanh ghi điều khiển trạng thái (CSR — *Control and Status Registers*)** trên FPGA qua PCIe mà không cần tổng hợp lại mạch! Nhờ vậy, khi gói tin thị trường khớp đúng điều kiện đã nạp sẵn, FPGA tự động bắn lệnh trong `52 ns` mà không cần gọi lên CPU; còn đối với những tín hiệu phức tạp chưa khớp mẫu, FPGA chuyển bản tin sạch đã được giải mã thẳng qua DMA lên ring buffer của chương trình Rust trên CPU để xử lý tiếp.

Và đây chính là lý do **Hardcaml** (OCaml) hay **RHDL** (Rust) tỏa sáng: thay vì đội ngũ FPGA (viết Verilog) và đội ngũ phần mềm (viết C++/Rust) nói hai ngôn ngữ khác nhau, hiểu sai đặc tả bố cục gói tin hay lệch dấu kiểm tra biên, cả hai phía cùng dùng chung hệ thống kiểu tĩnh mạnh. Mọi bất biến từ kích thước `PACKET_LEN = 20`, cấu trúc `HwPriceLevel`, tới quy tắc `RiskCircuit` đều được chứng minh bằng `32` bài kiểm thử chạy trong vài mili-giây ngay trên CPU trước khi xuất Verilog RTL đưa xuống silicon thật!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy về đường ống *Tick-to-Trade* và ranh giới kiến trúc lai qua ba tình huống tính toán thực tế:

1. Xét `HwPipeline::typical()` (`3 + 1 + 1 + 2 + 1 + 2 + 3 = 13` chu kỳ, `II = 3`, xung nhịp `250 MHz`). Giả sử bạn nâng cấp phần cứng thu phát mạng dùng bộ giải mã *cut-through* cực nhanh, giảm cả tầng `"MAC/PHY nhận khung"` và `"MAC/PHY phát khung"` từ `3` chu kỳ xuống còn `1` chu kỳ mỗi đầu. Độ trễ tính bằng chu kỳ và nanosecond giảm xuống bao nhiêu? Thông lượng tối đa mới (`packets_per_second`) tăng lên gấp mấy lần so với trước?
2. Ngược lại với câu 1, giữ nguyên tầng MAC/PHY là `3` chu kỳ, nhưng có người đề xuất tối ưu tầng `"Tính tín hiệu"` từ `2` chu kỳ xuống `1` chu kỳ và `"Dựng gói lệnh"` từ `2` chu kỳ xuống `1` chu kỳ. Tác động lên **độ trễ** và **thông lượng** khác nhau thế nào?
3. Một nhóm đề xuất đưa toàn bộ mô hình dự báo biến động gồm `120` tham số chỉnh lại mỗi sáng trước giờ mở cửa (`change_frequency = 250` lần/năm) lên thẳng logic tổng hợp FPGA. Theo quy tắc `assign_unit` và thực tế tổng hợp mạch, hệ thống sẽ gặp phải rủi ro vận hành nào? Giải pháp kiến trúc lai đúng đắn là gì?

- **Phân tích**:
  1. Khi cắt hai tầng MAC/PHY từ `3` xuống `1`: tổng chu kỳ độ trễ giảm từ `13` xuống $1 + 1 + 1 + 2 + 1 + 2 + 1 = 9$ chu kỳ (`36 ns`, giảm `30,8%` độ trễ!). Ấn tượng hơn nữa là tầng chậm nhất mới giờ thuộc về `"Tính tín hiệu"` và `"Dựng gói lệnh"` (`2` chu kỳ thay vì `3`), nên $\text{II}$ giảm từ `3` xuống `2` chu kỳ (`8 ns`), đẩy thông lượng tối đa từ `83,33` triệu gói/giây lên **`125` triệu gói/giây (tăng `1,5×`)**!
  2. Nếu giữ MAC/PHY là `3` chu kỳ và cắt `"Tính tín hiệu"` + `"Dựng gói lệnh"` từ `2` xuống `1`: **độ trễ** giảm được `2` chu kỳ (từ `13` xuống `11` chu kỳ = `44 ns`). Tuy nhiên, vì tầng chậm nhất vẫn là `MAC/PHY` (`3` chu kỳ), nên **khoảng khởi phát $\text{II}$ vẫn y nguyên là `3` và thông lượng tối đa không tăng thêm một gói nào**! Bài học: giảm độ trễ ở tầng không phải nút thắt vẫn giúp cải thiện độ trễ tổng (*latency*), nhưng muốn nâng thông lượng (*throughput*) thì bắt buộc phải cắt ở tầng có `cycles == II`.
  3. Theo `assign_unit`, bất kỳ tác vụ nào có `change_frequency > 4` dù nằm trên đường nóng đều phải ở lại `ExecutionUnit::Software`. Nếu cố đóng cứng thuật toán đổi hàng ngày vào mã HDL cần tổng hợp lại mỗi sáng, chỉ một lần công cụ Place & Route không hội tụ định thời (*timing closure failure*) lúc `08:45` sáng là bàn giao dịch buộc phải ngừng hoạt động hoặc chạy mã lỗi cũ! Giải pháp lai chuẩn mực là giữ cố định **khung tính toán tham số hóa** trên FPGA (nếu cần tính toán nhanh) và cập nhật `120` hệ số đó qua thanh ghi PCIe CSR từ tiến trình Rust mỗi sáng trong vài microsecond, hoặc giữ hẳn phần suy luận tham số biến động trên CPU.

</details>

---

## Đối chiếu Liên ngôn ngữ & Chuẩn mực Effective Rust

Tư duy phần cứng song song, kiểm soát độ rộng bit tĩnh và phân tách kiến trúc lai được biểu đạt rất khác nhau giữa ngôn ngữ mô tả phần cứng truyền thống, ngôn ngữ kịch bản mô phỏng và Rust 2024:

| Tiêu chí kỹ thuật | `C / SystemVerilog / HLS` | `Python (MyHDL / Cocotb)` | `Go (Mô phỏng hệ thống)` | `Rust 2024 (RHDL / crate ch79)` |
|---|---|---|---|---|
| **Kiểm soát chiều rộng bus & Kích thước tĩnh** | SystemVerilog kiểm tra chiều rộng lỏng lẻo (tự cắt bit cao hoặc đệm `0` âm thầm!); C/C++ dễ lệch con trỏ `&[u8]` khi ép kiểu. | Không có kiểu số nguyên độ rộng bit tĩnh lúc biên dịch; sai lệch kích thước chỉ bộc lộ ở thời điểm chạy mô phỏng. | Mảng cố định `[N]byte` tồn tại nhưng thiếu *const generics*; slice động dễ che khuất giả định phần cứng cố định. | Ép buộc kích thước tĩnh lúc biên dịch qua `[T; N]`, `const N: usize` và `try_into()`, chặn sai lệch bus ngay bằng `E0308` / `E0435`. |
| **Chống tràn số học trong cổng rủi ro** | Phép nhân số có dấu tràn trong C là **Undefined Behavior (UB)**; trong Verilog tràn bọc vòng lặng lẽ khiến lệnh khổng lồ lọt qua bộ lọc! | Số nguyên Python có độ chính xác tùy ý (`BigInt`) — mô phỏng rất êm nhưng hoàn toàn đánh lừa người viết về giới hạn `64` bit trên mạch silicon thật! | Phép nhân `int64` âm thầm bọc vòng (*wrap-around*) khi tràn, buộc lập trình viên phải tự viết hàm kiểm tra tràn thủ công. | `saturating_mul`, `saturating_add`, `saturating_abs` thuộc thư viện chuẩn giúp mô hình hóa chính xác phần cứng bão hòa (`i64::MAX`), 0 UB, 0 panic. |
| **Thời gian hằng số & Miễn nhiễm độ trễ đuôi** | SystemVerilog tổng hợp thẳng thành mạch song song thật; C HLS thường phụ thuộc `#pragma HLS PIPELINE II=1` dễ thất bại âm thầm nếu có phụ thuộc vòng. | Trình thông dịch Python + GIL chậm gấp hàng nghìn lần, chỉ dùng viết testbench kiểm chứng (*Cocotb*), không chạy được đường nóng thật. | Dù có goroutine nhẹ, bộ thu gom rác (*GC*) tạo gai độ trễ hàng trăm microsecond — không dùng làm đối tác đường nóng cho FPGA. | Dùng Rust cho **cả hai nửa của hệ thống lai**: mô phỏng `ch79` / RHDL tiền tổng hợp lẫn tiến trình CPU *kernel bypass* chạy thật không có GC! |
| **Vòng lặp kiểm thử trước tổng hợp** | Biên dịch RTL + mô phỏng qua ModelSim/Verilator tốn nhiều công cấu hình tách rời khỏi mã phần mềm ứng dụng. | Tốc độ thực thi mô phỏng chậm trên hàng triệu gói kiểm thử; thiếu tính an toàn kiểu cho cây lệnh lớn. | Chạy `go test` nhanh nhưng thiếu kiểu đại số `enum` vét cạn và kiểm soát bộ nhớ mức bit cho đường nóng. | Một lệnh `cargo test` duy nhất kiểm chứng đồng thời toán học cây rút gọn, sổ lệnh `8` mức, cổng rủi ro bão hòa và ngân sách đường ống trong vài mili-giây. |
| **Hệ sinh thái sinh phần cứng thực chiến** | Chuẩn công nghiệp tuyệt đối lâu đời cho ASIC/FPGA, nhưng chi phí nhân lực và bẫy `X`-optimism cao. | Dùng phổ biến cho xác minh giao thức (*Cocotb*) hơn là viết lõi sản xuất độ trễ thấp. | Gần như không có hệ sinh thái tổng hợp RTL sang Verilog công nghiệp. | **RHDL** (kế nhiệm `rust-hdl`) kế thừa trực tiếp tư duy của **Hardcaml** (Jane Street): viết một lần, kiểm chứng mạnh bằng kiểu, sinh Verilog sạch. |

### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Rẽ nhánh sớm trong mạch rủi ro thay cho đánh giá song song hằng thời gian**:
   - ❌ **Đối mẫu**: Viết chuỗi `if quantity <= 0 { return Err(...); } if price <= 0 { return Err(...); }` cho mô hình phần cứng — sinh ra biến thiên thời gian phản hồi theo vị trí lỗi, làm sai lệch tư duy về *branch misprediction* và che khuất các vi phạm phía sau.
   - ✅ **Chuẩn mực Rust 2024**: Đánh giá đồng thời mọi điều kiện độc lập thành cấu trúc bit/cờ `RejectFlags`, gộp qua `is_blocked()`, và đếm tổng vi phạm qua `count_raised()` với thời gian bất biến đúng `1` chu kỳ (`check_cycles() == 1`).
2. **Dùng `Vec` hoặc biến kích thước động trong cấu trúc dữ liệu phần cứng**:
   - ❌ **Đối mẫu**: Lưu sổ lệnh FPGA bằng `Vec<HwPriceLevel>` hoặc truyền tham số `levels: usize` để cấp phát linh hoạt — khiến mô hình phần mềm che giấu hoàn toàn áp lực tài nguyên Flip-Flop và độ sâu cây so sánh trên silicon.
   - ✅ **Chuẩn mực Rust 2024**: Dùng hằng số biên dịch `[HwPriceLevel; HW_LEVELS]` hoặc `const N: usize` generics (`CorrelationFilter<const N: usize>`) để khóa cứng kích thước ngay lúc biên dịch, phản ánh đúng kỷ luật bắt buộc phải biết trước diện tích lúc tổng hợp FPGA.
3. **Phép nhân/cộng có dấu trần gây tràn bọc vòng khi kiểm tra hạn mức**:
   - ❌ **Đối mẫu**: Viết `price * quantity > self.max_value` hoặc `(self.position + sign * quantity).abs() > self.max_position` — gặp đầu vào biên `(i64::MAX, i64::MAX)` hoặc `i64::MIN` sẽ kích hoạt panic trong debug và **tràn bọc vòng thành số âm lọt qua cổng rủi ro** trong release!
   - ✅ **Chuẩn mực Rust 2024**: Bắt buộc dùng `saturating_mul`, `saturating_add` và `saturating_abs()` đúng như thiết kế phần cứng kẹp bão hòa (*saturation arithmetic*) để bảo vệ bất biến mọi đầu vào cực trị đều bị chặn an toàn.
4. **Tính gộp tuần tự trên mô hình song song hoặc nhầm độ trễ với thông lượng**:
   - ❌ **Đối mẫu**: Dùng `fold` nối tiếp làm chuẩn thiết kế phần cứng, hoặc lấy tổng số chu kỳ của đường ống (`13` chu kỳ) để tính thông lượng gói/giây (nhầm $\sum c_i$ với $\max c_i$).
   - ✅ **Chuẩn mực Rust 2024**: Tận dụng tính kết hợp của phép toán Vị nhóm để dựng cây rút gọn độ sâu $\lceil \log_2 n \rceil$ (`xor_tree`), và tách biệt rạch ròi `latency_cycles()` ($\sum c_i$) khỏi `initiation_interval()` ($\max c_i$) trong `HwPipeline`.
5. **Đưa chiến lược thay đổi liên tục xuống FPGA chỉ vì nằm trên đường nóng**:
   - ❌ **Đối mẫu**: Nhồi cả mô hình định lượng sửa `200` lần/năm vào netlist tổng hợp FPGA vì thấy chiến lược nằm trên *hot path*, khiến mỗi lần thử nghiệm alpha phải chờ hàng giờ tổng hợp lại bitstream.
   - ✅ **Chuẩn mực Rust 2024**: Áp dụng ma trận hai trục `assign_unit` (`on_hot_path && change_frequency <= 4`): chỉ cố định phần khung giao thức, sổ lệnh và cổng rủi ro cứng lên phần cứng, còn chiến lược biến động cao và bộ điều chỉnh tham số nằm ở phần mềm CPU (nạp ngưỡng qua thanh ghi CSR).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc một tệp mã dài hơn `1.000` dòng liền một mạch mà không nắm được mối liên kết giữa từng khối mạch, năm thí nghiệm nhỏ, độc lập và tự biên dịch được dưới đây tách rời từng viên gạch phần cứng của chương để bạn tự chạy, thử nghiệm các giá trị biên và quan sát trực tiếp hành vi song song. Toàn bộ phiên bản tích hợp hoàn chỉnh kèm `32` bài kiểm thử đơn vị nằm tại [code/ch79/src/main.rs](./code/ch79/src/main.rs).

### Thí nghiệm 1: Tách trường Song song & Kiểm chứng Cây rút gọn XOR

Thí nghiệm đầu tiên xây dựng bộ tách khung `20` byte big-endian và đối chiếu hai hàm `xor_tree_lab` (cây nhị phân song song độ sâu $\lceil \log_2 n \rceil$) với `xor_seq_lab` (cộng dồn tuần tự độ sâu $n$). Bạn sẽ kiểm chứng tận mắt rằng trên mọi kích thước chẵn lẫn lẻ (`0, 1, 17, 64, 255, 1024`), hai cách tính luôn cho cùng một giá trị nhưng độ sâu tổ hợp của cây giảm từ `1.024` xuống chỉ còn `10` tầng.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MiniPacket {
    kind: u8,
    symbol_id: u32,
    price: i64,
    quantity: u32,
    is_valid: bool,
}

fn xor_tree_lab(data: &[u8]) -> u32 {
    let mut level: Vec<u32> = data.iter().map(|&b| b as u32).collect();
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            next.push(pair[0] ^ pair.get(1).copied().unwrap_or(0));
        }
        level = next;
    }
    level.first().copied().unwrap_or(0)
}

fn xor_seq_lab(data: &[u8]) -> u32 {
    data.iter().fold(0u32, |acc, &b| acc ^ b as u32)
}

fn extract_packet_lab(pkt: &[u8; 20]) -> MiniPacket {
    let kind = pkt[0];
    let symbol_id = u32::from_be_bytes(pkt[1..5].try_into().unwrap());
    let price = i64::from_be_bytes(pkt[5..13].try_into().unwrap());
    let quantity = u32::from_be_bytes(pkt[13..17].try_into().unwrap());
    let expected = u32::from_be_bytes([0, pkt[17], pkt[18], pkt[19]]);
    let is_valid = (xor_tree_lab(&pkt[..17]) & 0x00FF_FFFF) == expected;
    MiniPacket { kind, symbol_id, price, quantity, is_valid }
}

fn main() {
    for n in [0usize, 1, 17, 64, 255, 1024] {
        let buf: Vec<u8> = (0..n).map(|i| ((i * 29) % 251) as u8).collect();
        assert_eq!(xor_tree_lab(&buf), xor_seq_lab(&buf));
    }

    let mut raw = [0u8; 20];
    raw[0] = b'A';
    raw[1..5].copy_from_slice(&7u32.to_be_bytes());
    raw[5..13].copy_from_slice(&8_450i64.to_be_bytes());
    raw[13..17].copy_from_slice(&100u32.to_be_bytes());
    let cs = xor_tree_lab(&raw[..17]) & 0x00FF_FFFF;
    raw[17..20].copy_from_slice(&cs.to_be_bytes()[1..]);

    let ok = extract_packet_lab(&raw);
    assert!(ok.is_valid && ok.price == 8_450);
    raw[9] ^= 0x01; // Lật đúng 1 bit ở trường giá
    assert!(!extract_packet_lab(&raw).is_valid);
    println!("Thí nghiệm 1 OK: tách 20B song song trong 1 chu kỳ, cây XOR độ sâu 5 phát hiện lệch 1 bit.");
}
```

### Thí nghiệm 2: Sổ lệnh Thanh ghi Kích thước tĩnh (`MiniBook<const N: usize>`)

Thí nghiệm thứ hai mô phỏng sổ lệnh không cần sắp xếp lưu trên `N` thanh ghi phần cứng. Hãy quan sát cơ chế bốn nhánh xử lý trong `update`: ghi đè mức cũ, xóa sạch mức ma khi `quantity == 0` (đưa `price = 0`), điền ô trống và đẩy mức tệ nhất khi sổ đã đầy `N` ô — đồng thời kiểm tra chính xác độ sâu cây so sánh $\lceil \log_2 N \rceil$.

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct MiniLevel {
    price: i64,
    quantity: u32,
}

struct MiniBook<const N: usize> {
    bids: [MiniLevel; N],
}

impl<const N: usize> MiniBook<N> {
    fn new() -> Self {
        Self { bids: [MiniLevel::default(); N] }
    }

    fn best_bid(&self) -> Option<MiniLevel> {
        self.bids.iter().filter(|l| l.quantity > 0).max_by_key(|l| l.price).copied()
    }

    fn update(&mut self, price: i64, quantity: u32) {
        if let Some(slot) = self.bids.iter_mut().find(|l| l.price == price && l.quantity > 0) {
            slot.quantity = quantity;
            if quantity == 0 { slot.price = 0; } // Xóa mức ma khi khối lượng về 0
            return;
        }
        if quantity == 0 { return; }
        if let Some(empty) = self.bids.iter_mut().find(|l| l.quantity == 0) {
            *empty = MiniLevel { price, quantity };
            return;
        }
        if let Some(worst) = self.bids.iter_mut().min_by_key(|l| l.price)
            && price > worst.price
        {
            *worst = MiniLevel { price, quantity };
        }
    }
}

fn main() {
    let mut book: MiniBook<4> = MiniBook::new();
    for px in [8_000, 8_001, 8_002, 8_003] {
        book.update(px, 100);
    }
    assert_eq!(book.best_bid().unwrap().price, 8_003);

    // Sổ đầy 4 mức: giá 8_500 đẩy mức tệ nhất (8_000) ra; giá 7_000 bị bỏ qua
    book.update(8_500, 200);
    book.update(7_000, 500);
    assert_eq!(book.best_bid().unwrap().price, 8_500);
    assert!(book.bids.iter().all(|l| l.price != 8_000 && l.price != 7_000));

    // Hủy đỉnh 8_500 → tụt ngay về 8_003
    book.update(8_500, 0);
    assert_eq!(book.best_bid().unwrap().price, 8_003);
    println!("Thí nghiệm 2 OK: sổ 4 mức trong thanh ghi luôn giữ top-4 giá tốt nhất trong 1 chu kỳ.");
}
```

### Thí nghiệm 3: Mạch Rủi ro Hằng thời gian & Phép toán Bão hòa Biên cực trị

Thí nghiệm thứ ba chứng minh hai bất biến sống còn của cổng rủi ro phần cứng: (1) không rẽ nhánh sớm nên mọi vi phạm đồng thời đều bật cờ đầy đủ, và (2) dùng số học bão hòa (`saturating_mul`, `saturating_add`, `saturating_abs`) giúp giá trị biên `i64::MAX` hoặc `i64::MIN` không bao giờ gây tràn bọc vòng thành số âm hay panic.

```rust
#[derive(Debug, Clone, Copy, Default)]
struct MiniRiskFlags {
    invalid_qty: bool,
    invalid_px: bool,
    exceed_val: bool,
    exceed_pos: bool,
    kill_switch: bool,
}

impl MiniRiskFlags {
    fn blocked(self) -> bool {
        self.invalid_qty || self.invalid_px || self.exceed_val || self.exceed_pos || self.kill_switch
    }
    fn count(self) -> u32 {
        [self.invalid_qty, self.invalid_px, self.exceed_val, self.exceed_pos, self.kill_switch]
            .into_iter().filter(|&b| b).count() as u32
    }
}

struct MiniRisk {
    max_val: i64,
    max_pos: i64,
    pos: i64,
    kill: bool,
}

impl MiniRisk {
    fn check(&self, is_buy: bool, px: i64, qty: i64) -> MiniRiskFlags {
        let sign = if is_buy { 1i64 } else { -1 };
        MiniRiskFlags {
            invalid_qty: qty <= 0,
            invalid_px: px <= 0,
            exceed_val: px.saturating_mul(qty) > self.max_val,
            exceed_pos: self.pos.saturating_add(sign.saturating_mul(qty)).saturating_abs() > self.max_pos,
            kill_switch: self.kill,
        }
    }
}

fn main() {
    let risk = MiniRisk { max_val: 1_000_000, max_pos: 500, pos: -400, kill: false };
    assert!(!risk.check(true, 8_400, 100).blocked()); // -400 + 100 = -300 (an toàn)
    assert!(!risk.check(true, 100, 900).blocked());   // -400 + 900 = +500 (vừa trần)
    assert!(risk.check(false, 100, 101).exceed_pos);  // -400 - 101 = -501 (vượt trần)

    let multi = risk.check(true, 0, -5);
    assert!(multi.invalid_px && multi.invalid_qty && multi.count() == 2);

    // Chặn sạch giá trị tràn cực biên mà không bọc vòng hay panic
    let overflow = risk.check(true, i64::MAX, i64::MAX);
    assert!(overflow.exceed_val && overflow.exceed_pos && overflow.blocked());
    let min_abs = risk.check(false, 1, i64::MIN);
    assert!(min_abs.invalid_qty && min_abs.blocked());
    println!("Thí nghiệm 3 OK: mạch rủi ro 1 chu kỳ bắt đủ đa vi phạm và an toàn tuyệt đối trước tràn i64.");
}
```

### Thí nghiệm 4: Phân tách Độ trễ vs Thông lượng trên Đường ống *Tick-to-Trade*

Thí nghiệm thứ tư triển khai bộ tính toán đường ống ở `250 MHz` (`4 ns`/chu kỳ) trên `7` tầng đặc trưng (`3, 1, 1, 2, 1, 2, 3`), xác minh công thức $L = \sum c_i = 13$ (`52 ns`), $\text{II} = \max c_i = 3$ (`83,33M` gói/giây), và so sánh chi phí tổng chu kỳ khi chạy `1.000` gói tin ở chế độ có đường ống (`3.010` chu kỳ) so với không có đường ống (`13.000` chu kỳ).

```rust
struct MiniPipeline {
    stages: [(&'static str, u32); 7],
    ns_per_cycle: f64,
}

impl MiniPipeline {
    fn latency_cycles(&self) -> u32 {
        self.stages.iter().map(|&(_, c)| c).sum()
    }
    fn initiation_interval(&self) -> u32 {
        self.stages.iter().map(|&(_, c)| c).max().unwrap_or(1)
    }
    fn latency_ns(&self) -> f64 {
        self.latency_cycles() as f64 * self.ns_per_cycle
    }
    fn throughput_pps(&self) -> f64 {
        1e9 / (self.initiation_interval() as f64 * self.ns_per_cycle)
    }
    fn total_pipelined(&self, n: u32) -> u32 {
        if n == 0 { 0 } else { self.latency_cycles() + (n - 1) * self.initiation_interval() }
    }
}

fn main() {
    let pipe = MiniPipeline {
        stages: [
            ("MAC/PHY RX", 3), ("Tách trường", 1), ("Sổ lệnh", 1),
            ("Tín hiệu", 2), ("Rủi ro", 1), ("Đóng gói", 2), ("MAC/PHY TX", 3),
        ],
        ns_per_cycle: 4.0,
    };
    assert_eq!(pipe.latency_cycles(), 13);
    assert_eq!(pipe.initiation_interval(), 3);
    assert!((pipe.latency_ns() - 52.0).abs() < 1e-9);
    assert!(pipe.throughput_pps() > 83_000_000.0);

    let piped = pipe.total_pipelined(1_000);
    let unpiped = 1_000 * pipe.latency_cycles();
    assert_eq!(piped, 3_010);
    assert_eq!(unpiped, 13_000);
    println!(
        "Thí nghiệm 4 OK: Độ trễ = {:.0} ns · II = {} chu kỳ ({:.2}M gói/s) · 1000 gói nhanh gấp {:.2}×.",
        pipe.latency_ns(), pipe.initiation_interval(), pipe.throughput_pps() / 1e6,
        unpiped as f64 / piped as f64
    );
}
```

### Thí nghiệm 5: Ước lượng Tài nguyên Flip-Flop & Hoạch định Kiến trúc Lai CPU + FPGA

Thí nghiệm cuối cùng kết hợp hai nhiệm vụ kỹ thuật trước khi chạm tay vào HDL thật: tính toán trực tiếp số lượng Flip-Flop mà `HwOrderBook` và `PacketField` tiêu thụ trên silicon, sau đó chạy bộ phân tách hai trục (`on_hot_path` × `change_frequency`) để quyết định mô-đun nào xuống FPGA và mô-đun nào bắt buộc giữ trên máy chủ Rust CPU.

```rust
#[derive(Debug, PartialEq, Eq)]
enum Unit { Hardware, Software }

struct ModuleSpec {
    name: &'static str,
    on_hot_path: bool,
    changes_per_year: u32,
}

fn place_module(m: &ModuleSpec) -> Unit {
    if m.on_hot_path && m.changes_per_year <= 4 { Unit::Hardware } else { Unit::Software }
}

fn estimate_book_flip_flops(levels_per_side: usize) -> usize {
    // Mỗi HwPriceLevel giữ price (64 bit) + quantity (32 bit) = 96 bit; 2 phía bids + asks
    levels_per_side * 2 * (64 + 32)
}

fn main() {
    let ff_book = estimate_book_flip_flops(8);
    assert_eq!(ff_book, 1_536);

    let specs = [
        ModuleSpec { name: "Tách gói tin 20B", on_hot_path: true, changes_per_year: 1 },
        ModuleSpec { name: "Cập nhật sổ lệnh 8 mức", on_hot_path: true, changes_per_year: 2 },
        ModuleSpec { name: "Cổng rủi ro cứng", on_hot_path: true, changes_per_year: 3 },
        ModuleSpec { name: "Chiến lược định lượng", on_hot_path: true, changes_per_year: 200 },
        ModuleSpec { name: "Kiểm toán cuối ngày", on_hot_path: false, changes_per_year: 12 },
    ];
    assert_eq!(place_module(&specs[0]), Unit::Hardware);
    assert_eq!(place_module(&specs[3]), Unit::Software);
    assert_eq!(place_module(&specs[4]), Unit::Software);
    for s in &specs {
        println!("  - {:<26} -> {:?}", s.name, place_module(s));
    }
    println!("Thí nghiệm 5 OK: HwOrderBook(8) tốn {} Flip-Flop; chiến lược 200 lần/năm giữ ở Software.", ff_book);
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch79/src/main.rs](./code/ch79/src/main.rs))**: Triển khai trọn vẹn cả sáu tầng mô phỏng tư duy FPGA cho giao dịch bằng Rust 2024 thuần `std` (`0` phụ thuộc ngoài, không `#[allow(dead_code)]`, `32` bài kiểm thử đơn vị tất định). Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch79` và `cargo test -p ch79` (hoặc kiểm thử độc lập bằng `rustc --edition 2024 --test -D warnings code/ch79/src/main.rs`).

### Giải phẫu Kiến trúc Crate `ch79` & Bất biến Kiểm chứng

Crate [code/ch79/src/main.rs](./code/ch79/src/main.rs) tổ chức thành `6` phần gắn kết chặt chẽ với nhau qua `32` bài kiểm thử đơn vị:

1. **Chuẩn hóa thời gian xung nhịp (`NS_PER_CYCLE = 4.0`, `cycles_to_ns`)**: Chuyển đơn vị tư duy từ microsecond sang chu kỳ `4 ns` của FPGA `250 MHz`.
2. **Tách trường & Cây rút gọn (`PacketField`, `FieldExtractor`, `xor_tree`, `xor_tree_depth`, `xor_sequential`)**: Kiểm chứng qua `8` test rằng cây XOR trên mọi độ dài chẵn/lẻ khớp hoàn toàn với kết quả tuần tự, phát hiện mọi sai hỏng lật `1` bit trên cả `17` byte thân gói, từ chối gói ngắn, và luôn hoàn thành trong `1` chu kỳ.
3. **Sổ lệnh thanh ghi (`HW_LEVELS = 8`, `HwPriceLevel`, `HwOrderBook`)**: Kiểm chứng qua `7` test về đỉnh rỗng, hai chiều mua/bán, cập nhật ghi đè không trùng mức, xóa sạch mức khi `quantity == 0`, chính sách giữ top-`8` tốt nhất khi đầy ở cả hai phía `bids`/`asks`, và độ sâu cây so sánh bằng `3`.
4. **Mạch rủi ro hằng thời gian (`RejectFlags`, `RiskCircuit`)**: Kiểm chứng qua `7` test về lệnh hợp lệ, từng cờ đơn lẻ, đa vi phạm bật đồng thời nhiều cờ, chặn chiều bán khống, cộng vị thế hiện hữu, an toàn tuyệt đối trước tràn số `i64::MAX`, và bất biến thời gian `1` chu kỳ trên mọi đầu vào.
5. **Đường ống *Tick-to-Trade* (`PipelineStage`, `HwPipeline`, `software_latency_ns`)**: Kiểm chứng qua `6` test phân tách `latency_cycles = 13` (`52 ns`) khỏi `initiation_interval = 3` (`83,33M` gói/giây), đường ống vượt trội khi xử lý `1.000` gói, và độ trễ đánh bại bản phần mềm `3.400 ns` trên `50` lần.
6. **Phân tách kiến trúc lai (`ExecutionUnit`, `Feature`, `assign_unit`)**: Kiểm chứng qua `4` test về quy tắc đặt logic đường nóng ổn định vào `Hardware`, giữ chiến lược biến động cao (`200` lần/năm) và tác vụ đường lạnh ở `Software`, cùng chuyển đổi chu kỳ sang nanosecond.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc --edition 2024`

Khi mô hình hóa cấu trúc dữ liệu phần cứng cố định kích thước và mạch tổ hợp trong Rust 2024, trình biên dịch `rustc` đóng vai trò tương đương lớp kiểm tra ràng buộc tổng hợp sớm:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Runtime | Nguyên nhân trong mã nguồn tư duy FPGA | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0308`** | ``expected `[u8; 8]`, found `&[u8]` `` | Truyền lát cắt động `&packet[5..13]` trực tiếp vào `i64::from_be_bytes` — quên rằng dây dẫn phần cứng phải có độ rộng tĩnh biết trước. | Dùng `.try_into()` (`packet[5..13].try_into()`) hoặc lấy trực tiếp `[packet[5], ..., packet[12]]` trên mảng cố định. |
| **`E0435`** | `attempt to use a non-constant value in a constant` | Truyền biến chạy `levels: usize` vào khai báo mảng `[u64; levels]` — bộ nhớ thanh ghi FPGA không thể xác định kích thước lúc chạy! | Chuyển sang tham số hằng tổng quát `const N: usize` (`struct MiniBook<const N: usize>`) để phản ánh đúng ràng buộc tổng hợp phần cứng. |
| **`E0277` (`Default`)** | ``the trait bound `[u8; 64]: Default` is not satisfied`` | Gắn `#[derive(Default)]` lên khung dữ liệu rộng hơn `32` byte (như bộ đệm gói `[u8; 64]`). | Cài `impl Default` thủ công với `[0; 64]`, hoặc chia thành các trường phần cứng rời rạc nhỏ hơn `32` phần tử như `PacketField`. |
| **Lệch kết quả `xor_tree`** | `assertion failed: left == right` ở số byte lẻ | Ghép cặp trong cây rút gọn bỏ sót phần tử cuối khi `level.len()` lẻ, hoặc dùng phép toán không có tính kết hợp. | Dùng `pair.get(1).copied().unwrap_or(0)` (phần tử đơn vị của Vị nhóm XOR là `0`) để bảo toàn kết quả trên mọi độ dài $n$. |
| **Tràn số học cổng rủi ro** | `attempt to multiply with overflow` hoặc lọt lệnh biên `i64::MAX` | Dùng `*`, `+`, `.abs()` trần khi kiểm tra `price * quantity > max_value` khiến tràn bọc vòng thành số âm lọt lưới! | Dùng hoàn toàn `saturating_mul`, `saturating_add`, và `saturating_abs()` trong `RiskCircuit::check`. |
| **Tràn âm ước lượng tài nguyên** | `attempt to subtract with overflow` (panic debug) | Tính số bộ cộng trong cây `N - 1` bằng `N - 1` khi `N = 0` hoặc tính ngược chiều sâu LUT. | Dùng `N.saturating_sub(1)` khi viết công thức ước lượng LUT/DSP trên cấu trúc `const N: usize`. |

### Chẩn đoán thực tế từ `rustc --edition 2024`

Khi cố dùng biến chạy làm kích thước thanh ghi (`E0435`), gắn `#[derive(Default)]` cho mảng khung `64` byte (`E0277`), và truyền lát cắt động `&[u8]` vào `from_be_bytes` (`E0308`):

```rust,ignore
#[derive(Default)]
struct WideBusFrame {
    raw_bytes: [u8; 64],
}

fn decode_price(packet: &[u8]) -> i64 {
    i64::from_be_bytes(&packet[5..13])
}

fn alloc_hw_book(levels: usize) {
    let _regs: [u64; levels] = [0; levels];
}

fn main() {
    let _ = WideBusFrame::default();
    let _ = decode_price(&[0u8; 20]);
    alloc_hw_book(8);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0435]: attempt to use a non-constant value in a constant
  --> <anon>:11:22
   |
10 | fn alloc_hw_book(levels: usize) {
   |                  ------ this would need to be a `const`
11 |     let _regs: [u64; levels] = [0; levels];
   |                      ^^^^^^

error[E0435]: attempt to use a non-constant value in a constant
  --> <anon>:11:36
   |
10 | fn alloc_hw_book(levels: usize) {
   |                  ------ this would need to be a `const`
11 |     let _regs: [u64; levels] = [0; levels];
   |                                    ^^^^^^

error[E0277]: the trait bound `[u8; 64]: Default` is not satisfied
 --> <anon>:3:5
  |
1 | #[derive(Default)]
  |          ------- in this derive macro expansion
2 | struct WideBusFrame {
3 |     raw_bytes: [u8; 64],
  |     ^^^^^^^^^^^^^^^^^^^ the trait `Default` is not implemented for `[u8; 64]`
  |
  = help: the following other types implement trait `Default`:
            &[T]
            &mut [T]
            [T; 0]
            [T; 1]
          and 27 others

error[E0308]: mismatched types
    --> <anon>:7:24
     |
   7 |     i64::from_be_bytes(&packet[5..13])
     |     ------------------ ^^^^^^^^^^^^^^ expected `[u8; 8]`, found `&[u8]`
     |     |
     |     arguments to this function are incorrect
```

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 Điểm cốt lõi cần ghi nhớ

1. **FPGA phá vỡ bức tường PCIe DMA và độ trễ đuôi**: Bỏ qua CPU hoàn toàn đưa thời gian *tick-to-trade* từ `~805 ns` (*kernel bypass*) hoặc `3.400 ns` (POSIX) xuống `~52 ns` với phương sai bằng không.
2. **Tư duy không gian biến `if` thành bộ chọn (MUX)**: Cả hai nhánh đều đúc vật lý trên silicon và tính song song — diện tích cộng dồn nhưng độ trễ luôn là hằng số không dự đoán sai.
3. **Cây rút gọn & sổ lệnh thanh ghi chạy theo độ sâu logarit**: Nhờ tính kết hợp của Vị nhóm (`xor_tree`) và mảng thanh ghi tĩnh (`HwOrderBook`), chi phí phụ thuộc giảm từ $O(n)$ xuống $\lceil \log_2 n \rceil$ tầng tổ hợp trong `1` chu kỳ.
4. **Độ trễ ($\sum c_i$) khác hoàn toàn thông lượng ($\max c_i$)**: Đường ống sâu nâng thông lượng nhưng cộng thêm độ trễ chốt Flip-Flop; HFT luôn ưu tiên đường ống nông để gói tin đầu chạm sàn sớm nhất.
5. **Kiến trúc thực tế luôn là hệ lai CPU + FPGA**: Chỉ đưa đường nóng ổn định ít thay đổi xuống FPGA (`assign_unit`), giữ chiến lược biến động cao và tính toán phức tạp trên CPU Rust.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ lọc Tương quan Chéo Song song `CorrelationFilter<const N: usize>`)**:
   Thiết kế bộ lọc tương quan chéo chạy trên `N` khối DSP song song trong phần cứng để phát hiện mẫu hình giá theo cửa sổ trượt `N` nhịp:
   - Xây dựng `pub struct CorrelationFilter<const N: usize>` lưu hệ số `pub coeffs: [i32; N]`, thanh ghi dịch vòng `samples: [i32; N]` và con trỏ vòng `index: usize`.
   - Cài đặt `pub fn step(&mut self, sample: i32) -> i64` để nạp mẫu mới, tính đồng thời `N` tích `samples[j] * coeffs[i]` (nhớ thứ tự `i = 0` ứng với mẫu cũ nhất sau khi dịch vòng!), và cộng dồn qua cây nhị phân `tree_sum` độ sâu $\lceil \log_2 N \rceil$.
   - Cài đặt `pub fn resources(&self) -> (usize, usize, usize)` trả về `(số DSP = N, LUT ước lượng = N.saturating_sub(1) * 48, độ sâu cây)`. Viết `#[test]` kiểm chứng kết quả tương quan chính xác và tài nguyên cho `N = 16`, kèm `fn main()`.

2. **Bài tập 2 (Trung bình — Mạch Kiểm tra Rủi ro Thời gian Hằng số dùng Bitmask `ConstTimeRiskCircuit`)**:
   Cài đặt phiên bản mã hóa lý do từ chối thành **mặt nạ bit `u8` (`reasons`)** hoàn toàn không dùng câu lệnh `if`:
   - Xây dựng `pub struct ConstTimeRiskCircuit { pub min_price: u32, pub max_price: u32, pub max_quantity: u32, pub max_position: i32 }`.
   - Cài đặt `pub fn check(&self, price: u32, quantity: u32, position_after: i32) -> (bool, u8)` sao cho bit `0` báo giá thấp hơn `min_price`, bit `1` báo giá cao hơn `max_price`, bit `2` báo khối lượng vượt `max_quantity`, bit `3` báo vị thế vượt `max_position` (dùng `unsigned_abs()` để an toàn trước `i32::MIN`), và mọi điều kiện sai đều bật cùng lúc không bị che khuất.
   - Cài đặt `pub fn resources(&self) -> (usize, f64)` trả về `(128, 2.0)` (LUT và ns), cùng `#[test]` kiểm chứng cả lệnh hợp lệ, đa vi phạm, biên `i32::MIN`, và `fn main()`.

3. **Bài tập 3 (Nâng cao — Động cơ *Tick-to-Trade* FPGA Tích hợp `FpgaTickToTradeEngine`)**:
   Kết hợp trực tiếp các thành phần từ crate `ch79` (`FieldExtractor`, `HwOrderBook`, `RiskCircuit`, `HwPipeline`, `cycles_to_ns`, `RejectFlags`) để mô phỏng trọn vẹn một luồng xử lý bản tin thị trường thành lệnh phản xạ trên FPGA:
   - Xây dựng `pub struct FpgaTickToTradeEngine` gồm `pub extractor: FieldExtractor`, `pub book: HwOrderBook`, `pub risk: RiskCircuit`, `pub pipeline: HwPipeline`, `pub orders_sent: u64`, `pub packets_blocked: u64`, và `pub total_cycles_spent: u64`.
   - Cài đặt `pub fn on_wire_packet(&mut self, packet: &[u8], min_spread_to_trade: i64, order_qty: i64) -> Option<RejectFlags>`:
     1. Tách trường gói tin bằng `self.extractor.extract(packet)`. Nếu trả về `None` hoặc `!field.is_valid`, trả ngay `None` (không phát sinh lệnh).
     2. Nếu hợp lệ, cập nhật vào `self.book` với quy ước `is_buy = field.kind == b'B'` (`field.kind == b'S'` là bán). Kiểm tra `self.book.spread()`: nếu `spread >= min_spread_to_trade` và có `best_bid`, định giá đặt lệnh mới tại `best_bid.price + 1` với chiều mua `true`, đưa qua `self.risk.check(true, quote_px, order_qty)`.
     3. Nếu `flags.is_blocked()` là `false`, tăng `self.orders_sent += 1` và cộng `self.pipeline.latency_cycles()` vào `self.total_cycles_spent`; ngược lại tăng `self.packets_blocked += 1`. Trả về `Some(flags)`. (Nếu chưa đủ hai phía sổ lệnh hoặc `spread < min_spread_to_trade`, trả về `None`.)
   - Viết `#[test]` và `fn main()` kiểm chứng chuỗi gói tin hợp lệ, gói sai checksum, lệnh bị cổng rủi ro chặn, và tính tổng độ trễ nano-giây qua `cycles_to_ns`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Sử dụng thanh ghi dịch vòng (`samples[index] = sample; index = (index + 1) % N`): ngay sau khi tăng `index`, phần tử nằm tại `index` chính là **mẫu cũ nhất** trong cửa sổ `N` mẫu gần nhất, nên vòng lặp `for i in 0..N` đọc từ `(self.index + i) % N` sẽ ghép đúng thứ tự thời gian với `self.coeffs[i]`. Sau đó gộp mảng tích bằng cây cộng `tree_sum` giống hệt `xor_tree` nhưng thay `^` bằng `+` (và phần tử đơn vị bằng `0`).
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub struct CorrelationFilter<const N: usize> {
    pub coeffs: [i32; N],
    /// Thanh ghi dịch giữ N mẫu gần nhất.
    samples: [i32; N],
    index: usize,
}

impl<const N: usize> CorrelationFilter<N> {
    pub fn new(coeffs: [i32; N]) -> Self {
        Self {
            coeffs,
            samples: [0; N],
            index: 0,
        }
    }

    /// Một chu kỳ: đẩy mẫu mới vào và cho ra kết quả tương quan.
    /// Trên FPGA: N khối DSP song song + cây cộng độ sâu log2(N).
    pub fn step(&mut self, sample: i32) -> i64 {
        if N == 0 {
            return 0;
        }
        self.samples[self.index] = sample;
        self.index = (self.index + 1) % N;

        // Tất cả N tích được tính CÙNG LÚC trên phần cứng
        let mut products = [0i64; N];
        for (i, p) in products.iter_mut().enumerate() {
            let j = (self.index + i) % N; // i = 0 là mẫu CŨ nhất
            *p = self.samples[j] as i64 * self.coeffs[i] as i64;
        }
        tree_sum(&products)
    }

    /// N khối DSP + cây cộng. Với N=16: 16 DSP, độ sâu 4 tầng.
    pub fn resources(&self) -> (usize, usize, usize) {
        let depth = if N <= 1 {
            0
        } else {
            (N as f64).log2().ceil() as usize
        };
        (N, N.saturating_sub(1) * 48, depth) // (DSP, LUT cho cây cộng, độ sâu)
    }
}

/// Cộng theo cây: mỗi tầng gộp từng cặp, như cây XOR trong chương.
fn tree_sum(v: &[i64]) -> i64 {
    let mut level = v.to_vec();
    while level.len() > 1 {
        level = level
            .chunks(2)
            .map(|c| c[0] + c.get(1).copied().unwrap_or(0))
            .collect();
    }
    level.first().copied().unwrap_or(0)
}

#[test]
fn correlation_filter_computes_exact_sliding_dot_product_and_resources() {
    let mut f = CorrelationFilter::new([1, 2, 3, 4]);
    assert_eq!(f.step(10), 10 * 4);
    assert_eq!(f.step(20), 10 * 3 + 20 * 4);
    assert_eq!(f.step(30), 10 * 2 + 20 * 3 + 30 * 4);
    assert_eq!(f.step(40), 10 * 1 + 20 * 2 + 30 * 3 + 40 * 4);
    assert_eq!(f.step(50), 20 * 1 + 30 * 2 + 40 * 3 + 50 * 4);

    let f16 = CorrelationFilter::new([1; 16]);
    assert_eq!(f16.resources(), (16, 15 * 48, 4));
}

fn main() {
    let mut f = CorrelationFilter::new([1, 2, 3, 4]);
    let mut out = 0;
    for s in [10, 20, 30, 40, 50] {
        out = f.step(s);
    }
    println!(
        "Bài tập 1 OK: tương quan bước cuối = {out}, tài nguyên = {:?}",
        f.resources()
    );
}
```

Với `N = 16` ở `250 MHz`, bộ lọc này xử lý một mẫu mỗi `4 ns` với độ trễ cây cộng `4` tầng. CPU cùng phép tính phải nạp tuần tự `16` cặp từ bộ nhớ và thực hiện `16` phép nhân–cộng nối tiếp — chậm hơn nhiều lần và nhạy cảm với nhiễu cache.
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Đánh giá từng điều kiện thành `u8` (`0` hoặc `1`), kết hợp `pass` bằng phép `&` bit thay vì `&&` (tránh tối ưu hóa ngắn mạch), rồi ghép `reasons` bằng các phép dịch trái `<< 0..3` và phép `|` bit trên `(1 - ok_flag)`. Dùng `unsigned_abs()` thay cho `.abs()` để xử lý an toàn ngay cả khi `position_after == i32::MIN`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy)]
pub struct ConstTimeRiskCircuit {
    pub min_price: u32,
    pub max_price: u32,
    pub max_quantity: u32,
    pub max_position: i32,
}

impl ConstTimeRiskCircuit {
    /// KHÔNG có `if`. Mọi điều kiện tính song song rồi AND lại.
    /// Trên FPGA: 4 bộ so sánh + 1 cổng AND = ~128 LUT, độ trễ ~2 ns cố định.
    pub fn check(&self, price: u32, quantity: u32, position_after: i32) -> (bool, u8) {
        // Mỗi biến là 0 hoặc 1 — trên phần cứng là một dây
        let price_above_min = (price >= self.min_price) as u8;
        let price_below_max = (price <= self.max_price) as u8;
        let quantity_ok = (quantity <= self.max_quantity) as u8;
        let position_ok =
            (position_after.unsigned_abs() <= self.max_position.unsigned_abs()) as u8;

        let pass = price_above_min & price_below_max & quantity_ok & position_ok;

        // Mã lý do: vector bit, KHÔNG phải chuỗi if-else.
        // Trên phần cứng mọi bit được tính cùng lúc.
        let reasons = (1 - price_above_min)
            | ((1 - price_below_max) << 1)
            | ((1 - quantity_ok) << 2)
            | ((1 - position_ok) << 3);

        (pass == 1, reasons)
    }

    pub fn resources(&self) -> (usize, f64) {
        // 3 bộ so sánh 32 bit + 1 bộ 32 bit có dấu ≈ 128 LUT
        (128, 2.0) // (LUT, ns)
    }
}

#[test]
fn const_time_risk_reports_all_violated_bits_without_masking() {
    let rc = ConstTimeRiskCircuit {
        min_price: 100,
        max_price: 500,
        max_quantity: 50,
        max_position: 200,
    };
    assert_eq!(rc.check(250, 20, -150), (true, 0b0000));

    // Vi phạm đồng thời giá < min_price (bit 0), qty > max_quantity (bit 2), pos vượt trần (bit 3)
    assert_eq!(rc.check(50, 99, i32::MIN), (false, 0b1101));

    // Giá > max_price (bit 1) + qty vượt trần (bit 2)
    assert_eq!(rc.check(900, 51, 0), (false, 0b0110));
    assert_eq!(rc.resources(), (128, 2.0));
}

fn main() {
    let rc = ConstTimeRiskCircuit {
        min_price: 100,
        max_price: 500,
        max_quantity: 50,
        max_position: 200,
    };
    let (ok, mask) = rc.check(50, 99, 250);
    println!("Bài tập 2 OK: passed={ok}, reasons_bitmask=0b{mask:04b}");
}
```

Điểm mấu chốt: `reasons` là **vector bit**, nên bạn biết **tất cả** các luật bị vi phạm trong cùng một nhịp, giải quyết triệt để vấn đề "luật trước che khuất luật sau" ở Chương 77. Khi đưa kỹ thuật viết không nhánh về **phần mềm CPU**, nhớ rằng trình biên dịch LLVM vẫn có quyền tự sinh nhánh nhảy máy — nếu viết mã mật mã học thời gian hằng số trên CPU, hãy dùng crate chuyên dụng như `subtle`; còn trên FPGA, phần mô tả này tổng hợp thẳng thành các cổng logic song song vật lý.
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Nhờ `mod sol` kế thừa trực tiếp toàn bộ kiểu công khai của crate `ch79`, bạn chỉ cần gắn `FieldExtractor`, `HwOrderBook`, `RiskCircuit` và `HwPipeline::typical()` vào `FpgaTickToTradeEngine`. Nhớ kiểm tra cả `self.extractor.extract(packet)` trả `Some(field)` **và** `field.is_valid` trước khi chạm vào `self.book.update(...)`; khi `flags.is_blocked()` là `false`, cập nhật vị thế `self.risk.position += order_qty` (nếu muốn theo dõi vị thế tích lũy) hoặc giữ cấu hình kiểm tra sạch, cộng `self.pipeline.latency_cycles()` và trả `Some(flags)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct FpgaTickToTradeEngine {
    pub extractor: FieldExtractor,
    pub book: HwOrderBook,
    pub risk: RiskCircuit,
    pub pipeline: HwPipeline,
    pub orders_sent: u64,
    pub packets_blocked: u64,
    pub total_cycles_spent: u64,
}

impl FpgaTickToTradeEngine {
    pub fn new(risk: RiskCircuit) -> Self {
        Self {
            extractor: FieldExtractor::default(),
            book: HwOrderBook::default(),
            risk,
            pipeline: HwPipeline::typical(),
            orders_sent: 0,
            packets_blocked: 0,
            total_cycles_spent: 0,
        }
    }

    pub fn on_wire_packet(
        &mut self,
        packet: &[u8],
        min_spread_to_trade: i64,
        order_qty: i64,
    ) -> Option<RejectFlags> {
        let field = self.extractor.extract(packet)?;
        if !field.is_valid {
            return None;
        }

        let is_buy = field.kind == b'B';
        self.book.update(is_buy, field.price, field.quantity);

        let spread = self.book.spread()?;
        let best_bid = self.book.best_bid()?;
        if spread < min_spread_to_trade {
            return None;
        }

        let quote_px = best_bid.price.saturating_add(1);
        let flags = self.risk.check(true, quote_px, order_qty);
        if flags.is_blocked() {
            self.packets_blocked += 1;
        } else {
            self.orders_sent += 1;
            self.risk.position = self.risk.position.saturating_add(order_qty);
            self.total_cycles_spent += self.pipeline.latency_cycles() as u64;
        }
        Some(flags)
    }
}

fn make_wire_packet(kind: u8, symbol_id: u32, price: i64, qty: u32) -> Vec<u8> {
    let mut p = vec![kind];
    p.extend_from_slice(&symbol_id.to_be_bytes());
    p.extend_from_slice(&price.to_be_bytes());
    p.extend_from_slice(&qty.to_be_bytes());
    let cs = xor_tree(&p) & 0x00FF_FFFF;
    p.extend_from_slice(&cs.to_be_bytes()[1..]);
    p
}

#[test]
fn fpga_engine_processes_wire_packets_and_enforces_risk_gate() {
    let mut eng = FpgaTickToTradeEngine::new(RiskCircuit {
        max_value: 2_000_000,
        max_position: 150,
        position: 0,
        kill_switch: false,
    });

    // Nạp bên mua 8_400: chưa có bên bán nên chưa phát lệnh
    let bid_pkt = make_wire_packet(b'B', 7, 8_400, 500);
    assert_eq!(eng.on_wire_packet(&bid_pkt, 5, 100), None);

    // Gói sai checksum bị bỏ qua, không được phép làm bẩn sổ lệnh
    let mut bad_pkt = make_wire_packet(b'S', 7, 8_420, 400);
    bad_pkt[19] ^= 0xFF;
    assert_eq!(eng.on_wire_packet(&bad_pkt, 5, 100), None);
    assert_eq!(eng.book.best_ask(), None);

    // Gói bán hợp lệ 8_420 → spread = 20 >= 5 → bắn lệnh mua 100 @ 8_401 (vị thế lên 100)
    let ask_pkt = make_wire_packet(b'S', 7, 8_420, 400);
    let flags1 = eng.on_wire_packet(&ask_pkt, 5, 100).unwrap();
    assert!(!flags1.is_blocked());
    assert_eq!(eng.orders_sent, 1);
    assert_eq!(eng.total_cycles_spent, 13);

    // Gói tiếp theo vẫn thỏa spread, nhưng mua thêm 100 sẽ vượt max_position=150 → BỊ CHẶN!
    let ask_pkt2 = make_wire_packet(b'S', 7, 8_425, 300);
    let flags2 = eng.on_wire_packet(&ask_pkt2, 5, 100).unwrap();
    assert!(flags2.exceed_position && flags2.is_blocked());
    assert_eq!(eng.packets_blocked, 1);
    assert_eq!(eng.orders_sent, 1);
}

fn main() {
    let mut eng = FpgaTickToTradeEngine::new(RiskCircuit {
        max_value: 5_000_000,
        max_position: 500,
        position: 0,
        kill_switch: false,
    });
    let _ = eng.on_wire_packet(&make_wire_packet(b'B', 7, 8_400, 500), 5, 100);
    let _ = eng.on_wire_packet(&make_wire_packet(b'S', 7, 8_420, 400), 5, 100);
    println!(
        "Bài tập 3 OK: đã phát {} lệnh trong {} chu kỳ = {:.0} ns",
        eng.orders_sent,
        eng.total_cycles_spent,
        cycles_to_ns(eng.total_cycles_spent as u32)
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Ulrich Drepper — *What Every Programmer Should Know About Memory* (Red Hat, 2007): Cache lines, Prefetching, False Sharing & AoS vs SoA.
2. David B. Kirk & Wen-mei W. Hwu — *Programming Massively Parallel Processors (PMPP)*, 4th ed. (Morgan Kaufmann, 2022): SIMT Warps, Coalesced Access & Shared Memory Bank Conflicts.
3. Agner Fog — *Optimizing Subroutines in Assembly Language & Microarchitecture* & *LeetCPU / LeetGPU Public Challenge Taxonomies*.
