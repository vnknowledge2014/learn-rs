# Chương 67: FPGA & Thiết kế phần cứng số — Khi Chương Trình Trở Thành Mạch Điện (Digital Hardware Design in Rust)

## Giới thiệu & Mục tiêu học tập

Trong suốt hành trình từ [Chương 01](./chuong_01.md) đến [Chương 66](./chuong_66.md), mọi chương trình bạn viết — dù chạy trên máy chủ đám mây nhiều nhân hay trên vi điều khiển bare-metal vỏn vẹn `32 KB` SRAM — đều chia sẻ chung một giả định nền tảng: **bạn đang viết một chuỗi chỉ thị để chạy tuần tự trên một con chip silicon cố định do người khác chế tạo sẵn**. Con chip đó quy định sẵn độ rộng thanh ghi `32` bit hay `64` bit, quy định sẵn số bộ cộng và bộ nhân trong ALU, và buộc mọi phép toán phải xếp hàng chờ bộ nạp lệnh CPU giải mã theo từng chu kỳ xung nhịp. Chương 67 đảo ngược hoàn toàn mối quan hệ đó: thay vì viết phần mềm chạy *trên* phần cứng, bạn sẽ dùng hệ thống kiểu của Rust để **thiết kế chính cấu trúc phần cứng số** bên trong một con chip **FPGA** (*Field-Programmable Gate Array*).

Sự chuyển dịch từ phần mềm sang phần cứng không đơn thuần là đổi cú pháp lập trình, mà là bước nhảy từ **song song theo thời gian** (*time-multiplexed execution*) sang **song song theo không gian** (*spatial computation*). Trên CPU, một vòng lặp `for i in 0..8` thực thi `8` lần lặp tuần tự qua cùng một bộ ALU vật lý; trên FPGA, vòng lặp tương ứng ở giai đoạn tổng hợp (*synthesis*) sẽ trải phẳng thành **`8` mạch phần cứng độc lập đặt cạnh nhau trên mặt silicon**, tất cả nhận điện áp và chuyển trạng thái đồng thời trong đúng một nhịp xung. Tương tự, một câu lệnh rẽ nhánh `if cond { a } else { b }` không còn là lệnh nhảy có điều kiện có thể gây trượt dự đoán rẽ nhánh (*branch misprediction*), mà trở thành một **bộ chọn kênh (*multiplexer*)** nơi cả hai nhánh `a` lẫn `b` đều tồn tại vật lý, cùng tiêu thụ diện tích cổng logic và cùng được tính toán song song trước khi dây chọn `cond` quyết định giữ kết quả nào.

Chính bản chất vật lý không khoan nhượng đó biến việc gỡ lỗi phần cứng truyền thống trở thành một bài toán kinh tế và kỹ thuật cực kỳ khắc nghiệt. Trong phát triển phần mềm thông thường, sửa một lỗi logic và chạy lại bài kiểm thử chỉ mất vài giây; trái lại, trên luồng công cụ FPGA hiện đại, mỗi vòng biên dịch từ mã mô tả phần cứng (**HDL** — *Hardware Description Language* như Verilog hoặc VHDL) qua các pha **Tổng hợp (*Synthesis*)**, **Đặt và Nối dây (*Place and Route*)** rồi sinh **tệp Bitstream** có thể kéo dài từ `15` đến hơn `45` phút đối với thiết kế cỡ trung bình — và chỉ cần một ràng buộc thời gian bị vi phạm hoặc một thanh ghi quên reset là toàn bộ vòng lặp gần một giờ đồng hồ phải chạy lại từ đầu. Thực tế lịch sử ngành bán dẫn và thiết kế mạch số từng chứng kiến những sự cố đắt giá bắt nguồn trực tiếp từ khoảng trống kiểm chứng tĩnh và sự lệch pha giữa mô phỏng với phần cứng thật:

1. **Lỗi Bảng Tra Cứu Intel Pentium FDIV (1994 — Thiệt hại \$475 triệu USD)**: Để tăng tốc phép chia dấu phẩy động so với thế hệ 486, vi xử lý Pentium sử dụng thuật toán chia SRT dựa trên một bảng tra cứu lưu cứng trên silicon thông qua mảng logic lập trình được (**PLA** — *Programmable Logic Array*). Trong quá trình tạo dữ liệu thiết kế, một sai sót ở khâu kịch bản đã làm thiếu mất `5` ô hoạt động trong hàng nghìn ô của bảng tra, khiến phần cứng mặc định đọc về giá trị `0` thay vì hằng số hiệu chỉnh tương ứng. Vì xác suất chạm đúng `5` ô khuyết rất nhỏ trong các phép thử ngẫu nhiên thông thường, con chip đã xuất xưởng hàng triệu chiếc trước khi giáo sư Thomas R. Nicely phát hiện sai số vào cuối năm 1994, buộc Intel phải ghi nhận khoản chi phí dự phòng **\$475 triệu USD** cho chiến dịch thu hồi và thay thế toàn cầu. Bài học cốt lõi vẫn còn nguyên giá trị cho tới ngày nay: một mạch số hoặc bảng tra cứu **LUT** (*Look-Up Table*) chỉ đáng tin cậy khi được kiểm chứng vét cạn hoặc chứng minh tính đúng đắn ở tầng mô tả cao hơn trước khi chốt xuống silicon.
2. **Độ vênh Mô phỏng – Tổng hợp & Bẫy Lan truyền `X` (*Simulation–Synthesis Mismatch & X-Propagation*)**: Trong ngôn ngữ mô phỏng RTL chuẩn IEEE 1364 (Verilog), một dây tín hiệu mang bốn trạng thái `0`, `1`, `X` (không xác định) và `Z` (trở kháng cao). Khi một flip-flop chưa được reset hoặc một nhánh `case` bị bỏ sót, bộ mô phỏng RTL truyền thống thường mắc lỗi **lạc quan `X` (*X-optimism*)**: gặp câu lệnh `if (ctrl)` với `ctrl == X`, trình mô phỏng âm thầm rẽ vào nhánh `else` như thể `ctrl == 0` và cho bài kiểm thử đi qua xanh rờn! Nhưng khi trình tổng hợp chuyển xuống cổng vật lý hai trạng thái (`0`/`1`), nó coi `X` là giá trị tùy chọn (*don't care*) để rút gọn cổng logic — kết quả là mạch chạy đúng trên máy trạm nhưng khóa cứng máy trạng thái hoặc phát xung rác trên bo mạch FPGA thật.
3. **Siêu ổn định khi Vượt Miền Xung nhịp (*Clock Domain Crossing — CDC & Metastability*)**: Mô phỏng RTL thuần logic thường giả định các sườn xung nhịp lý tưởng tức thời với độ trễ bằng `0` hoặc đơn vị cố định. Trong mạch thật, khi một tín hiệu đi từ khối logic chạy ở nhịp `250 MHz` sang khối khác chạy ở nhịp `50 MHz` không đồng pha mà thiếu bộ đồng bộ nhiều tầng flip-flop, sườn xung nhịp đích có thể bắt đúng khoảnh khắc điện áp đang chuyển dở, vi phạm thời gian thiết lập (*setup time*) hoặc thời gian giữ (*hold time*). Flip-flop rơi vào trạng thái **siêu ổn định (*metastable*)** — điện áp lơ lửng giữa `0` và `1` trước khi ngã ngẫu nhiên về một phía ở mỗi bit khác nhau, làm xé nát dữ liệu trên bus mà mô phỏng hàm thông thường hoàn toàn không phát hiện được.

Chương này xây dựng lại tư duy thiết kế phần cứng số từ nguyên lý vật lý gốc bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài) trong crate `code/ch67/src/main.rs`, lấy cảm hứng từ triết lý của dự án [rust-hdl](https://github.com/samitbasu/rust-hdl) và thế hệ kế nhiệm **`rhdl`** (Samit Basu), tương đồng với cách hệ sinh thái **Hardcaml** của Jane Street (OCaml) hay **Spade** / **Veryl** sử dụng hệ thống kiểu mạnh để bắt lỗi thiết kế lúc biên dịch, mô phỏng và kiểm thử tốc độ cao ngay trong `cargo test`, rồi mới sinh mã **Verilog RTL** sạch để nạp xuống FPGA. Chương này nối liền kiến thức từ kiến trúc phần cứng nền tảng ([Chương 01](./chuong_01.md)), biểu diễn nhị phân và kiểu nguyên thủy ([Chương 03](./chuong_03.md)), quyền sở hữu và di chuyển ([Chương 06](./chuong_06.md)), kiểu liệt kê và vét cạn mẫu ([Chương 10](./chuong_10.md)), xử lý lỗi tường minh `Result` ([Chương 11](./chuong_11.md)), trait và phạm vi đóng gói ([Chương 12](./chuong_12.md)), nghệ thuật **Typestate** và làm trạng thái sai không thể biểu diễn được ([Chương 20](./chuong_20.md)), phân tích độ phức tạp và đồ thị DAG ([Chương 25](./chuong_25.md)–[Chương 30](./chuong_30.md)), kiểm thử vét cạn và theo tính chất ([Chương 55](./chuong_55.md)), cầu nối từ vi điều khiển bare-metal ([Chương 66](./chuong_66.md)), và tạo nền móng trực tiếp cho thiết kế đường ống giao dịch FPGA độ trễ thấp ở [Chương 79](./chuong_79.md) (mọi thuật ngữ Việt–Anh được chuẩn hóa tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân tích kiến trúc vật lý của FPGA gồm LUT, flip-flop, mạng nối và chu trình từ HDL tới bitstream.
- Áp dụng logic bốn trạng thái 0, 1, X, Z để dò xung đột bus và kiểm soát giá trị điều khiển.
- Tổng hợp mạch tổ hợp bằng bảng tra cứu LUT-4, LUT-6 và bảo vệ chiều rộng bus với kiểu `Bits<W>`.
- Đánh giá đánh đổi diện tích với tốc độ giữa bộ cộng nhớ nối tiếp và cây tiền tố Kogge–Stone.
- Mô phỏng mạch tuần tự đồng bộ, máy trạng thái an toàn và bộ đồng bộ hai tầng qua miền xung nhịp.
- Phân biệt độ trễ với thông lượng, cài bắt tay Valid/Ready và xuất mã Verilog sau phân tích STA.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Nếu lập trình trên CPU giống như thuê **một đầu bếp thiên tài làm tuần tự mọi công đoạn cho từng đĩa thức ăn**, thì thiết kế phần cứng số trên FPGA giống như **xây dựng cả một nhà máy dây chuyền cơ khí**, nơi mỗi công đoạn là một trạm máy chuyên dụng chạy vĩnh viễn song song với mọi trạm khác.

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│      HÌNH TƯỢNG: PHẦN MỀM (ĐẦU BẾP CPU) VS PHẦN CỨNG (DÂY CHUYỀN FPGA KHÔNG GIAN)               │
├───────────────────────────────────────────────┬─────────────────────────────────────────────────┤
│  PHẦN MỀM (CPU — Song song theo THỜI GIAN)    │  PHẦN CỨNG (FPGA — Song song theo KHÔNG GIAN)   │
│  ─────────────────────────────────────────    │  ────────────────────────────────────────────   │
│  • Một đầu bếp làm tất cả qua 1 bếp đơn:      │  • Bốn trạm máy vật lý nối thẳng bằng băng      │
│    thái → xào → nêm → bày (1 món xong mới     │    chuyền cố định, chạy ĐỒNG THỜI mỗi nhịp:     │
│    bắt đầu món kế).                           │    ┌──────┐  ┌─────┐  ┌─────┐  ┌───────┐        │
│  • Đổi món? Chỉ cần đổi tờ công thức (ms).    │    │ Thái │─►│ Xào │─►│ Nêm │─►│ Bày   │        │
│  • `for i in 0..8` = đầu bếp làm đi làm lại   │    └──────┘  └─────┘  └─────┘  └───────┘        │
│    8 lần trên cùng một cái chảo.              │  • `for i in 0..8` = đặt 8 cái chảo cạnh nhau!  │
│  • Nhanh gấp đôi = rèn tay đầu bếp nhanh hơn. │  • Đổi món? Phải tháo xưởng xây dây chuyền!     │
├───────────────────────────────────────────────┴─────────────────────────────────────────────────┤
│  1. ĐỘ TRỄ (LATENCY) VS THÔNG LƯỢNG (THROUGHPUT) — HAI ĐẠI LƯỢNG TUYỆT ĐỐI KHÔNG ĐỒNG NHẤT:     │
│     • Mỗi đĩa rau vẫn mất đúng 4 công đoạn mới ra khỏi cuối dây chuyền → ĐỘ TRỄ = 4 nhịp.       │
│     • Nhưng khi dây chuyền đã đầy, CỨ MỖI NHỊP lại có 1 đĩa thành phẩm → THÔNG LƯỢNG ×4!        │
│                                                                                                 │
│  2. LOGIC 4 TRẠNG THÁI (`0 / 1 / X / Z`) & GIÁ TRỊ ĐIỀU KHIỂN:                                  │
│     • Trạng thái `X`: "Chưa ai kiểm tra công tắc B, hoặc hai người gạt ngược chiều vào 1 dây!"  │
│     • Hỏi: "Cả hai công tắc A và B đều BẬT chứ?" (Cổng AND)                                     │
│       Nếu công tắc A chắc chắn TẮT (`0`), đáp án chắc chắn KHÔNG (`0`) dù B đang `X`! (`0·X=0`) │
│     • Hỏi: "Đúng MỘT công tắc bật chứ?" (Cổng XOR) → Bắt buộc biết B, nên `0 XOR X = X`!        │
│     • Trạng thái `Z` (Trở kháng cao): Phích cắm đang rút khỏi ổ! Dây chung chỉ nhận nguồn nào   │
│       đang cắm (`resolve_bus`); hai người cùng cắm nguồn trái cực `1` và `0` → chập mạch `X`!   │
│                                                                                                 │
│  3. FLIP-FLOP D = MÁY ẢNH CHỤP ĐÚNG SƯỜN LÊN & ĐỒNG BỘ MIỀN XUNG NHỊP (`CDC 2-FF`):             │
│     • Giữa hai tiếng tách bấm máy (sườn lên clock), cảnh vật đổi thế nào cũng mặc kệ; đúng      │
│       khoảnh khắc bấm máy, giá trị được CHỐT vào phim. Chưa bấm phát nào = phim trắng (`X`).    │
│     • Hai dàn trống gõ hai nhịp lệch pha (`ClkFast` vs `ClkSlow`): đưa mảnh giấy trực tiếp lúc  │
│       người nhận đang vung dùi dễ làm rách đôi chữ (`metastability`). Giải pháp: đặt hai khay   │
│       chuyền nối tiếp ở bàn người nhận (`TwoFlopSynchronizer`) để ổn định trước khi đọc!        │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Hình tượng dây chuyền cơ khí giải thích trọn vẹn vì sao tư duy lập trình phần mềm thường va chạm mạnh khi bước sang thiết kế FPGA: trong thế giới phần cứng số, **mọi khối mã bạn viết ra đều chiếm diện tích silicon thật và chạy vĩnh viễn ở mọi chu kỳ xung nhịp**. Không có hàm nào "được gọi khi cần" rồi biến mất khỏi bộ nhớ, không có phép `push` mở rộng kích thước động khi đầy bộ đệm, và mọi nhánh logic không đồng bộ về thời gian hoặc lệch chiều rộng dây đều trở thành thảm họa vật lý nếu không được hệ thống kiểu ngăn chặn ngay từ trước pha tổng hợp.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc Vật lý FPGA, Chu trình Bitstream & Mô hình Song song Không gian

Khi một lập trình viên mới tiếp cận FPGA, nhầm lẫn phổ biến nhất là hình dung bên trong con chip chứa hàng triệu cổng `AND`, `OR`, `NOT` rời rạc được hàn dây theo đúng netlist do bạn viết. Trên thực tế sản xuất bán dẫn, nếu chỉ đúc sẵn cổng logic cố định thì mạch đã không thể lập trình lại được sau khi xuất xưởng. Thay vào đó, một con chip FPGA hiện đại là một **mạng lưới hai chiều đồng nhất gồm bốn loại tài nguyên silicon cấu hình được**:

| Khối phần cứng trên FPGA | Cấu trúc vật lý bên trong | Vai trò trong thiết kế số | Chi phí tương ứng trên chip |
|---|---|---|---|
| **LUT (*Look-Up Table*)** | Mảng `16` bit SRAM (`LUT-4`) hoặc `64` bit SRAM (`LUT-6`) kèm cây mux giải mã địa chỉ. | Thực thi **bất kỳ** hàm logic tổ hợp 4 biến hoặc 6 biến nào chỉ bằng phép tra bảng. | Đơn vị diện tích cơ bản nhất (một FPGA cỡ trung có `50.000–500.000` LUT). |
| **Flip-Flop D (`FF`)** | Một ô nhớ chốt trạng thái kích hoạt theo sườn lên (*rising edge*) của xung nhịp đồng hồ. | Lưu giữ trạng thái tuần tự, ngăn cách các tầng đường ống, chia nhỏ đường tới hạn. | Thường ghép cặp `1–2` FF ngay sau đầu ra mỗi LUT trong cùng một *Logic Slice*. |
| **DSP Slice (*Digital Signal Processor*)** | Bộ nhân-cộng cứng (`18×25` hoặc `27×18` bit) đúc sẵn bằng transistor chuyên dụng. | Xử lý phép nhân và tích lũy tốc độ cao mà không phải đốt hàng trăm LUT để dựng mảng cộng. | Tài nguyên hữu hạn (`100–2.000` khối); hết DSP buộc phải rơi về LUT chậm hơn. |
| **BRAM (*Block RAM*)** | Các khối SRAM hai cổng cố định dung lượng `18 Kb` hoặc `36 Kb` mỗi khối. | Lưu FIFO đệm gói tin, bảng tra lớn, bộ nhớ đệm thanh ghi nhiều kilobyte. | Dùng FF để làm bộ nhớ vài kilobyte sẽ cạn sạch logic; phải ánh xạ sang BRAM. |

Toàn bộ các đảo logic (*CLB — Configurable Logic Block*), DSP và BRAM được nối với nhau qua **ma trận dây dẫn và hộp công tắc (*Routing Fabric & Switch Matrices*)**. Trên quy trình bán dẫn hiện đại (ví dụ `28 nm`, `16 nm` hay `7 nm`), **độ trễ truyền tín hiệu trên dây nối đồng và công tắc định tuyến thường chiếm tới `60%–75%` tổng độ trễ đường tới hạn**, lớn hơn cả thời gian chuyển mạch bên trong bản thân LUT! Chính vì vậy, việc một hàm viết bằng Rust hay Verilog tổng hợp ra ít tầng cổng hơn và ít dây chéo (*fan-out* thấp) hơn mang ý nghĩa sống còn đối với tần số xung nhịp tối đa mà mạch đạt được.

Quy trình biến mã mô tả phần cứng thành mạch điện chạy được trên FPGA thật gồm bốn pha kế tiếp nhau, nơi mỗi pha bộc lộ một lớp lỗi hoàn toàn khác nhau:

```text
LUỒNG BIÊN DỊCH PHẦN CỨNG TỪ RUST / HDL ĐẾN BITSTREAM FPGA & ĐIỂM CHẶN LỖI
───────────────────────────────────────────────────────────────────────────────────────────────

  [1] MÔ TẢ KIẾN TRÚC (Rust / rhdl / Verilog)   ◀── Lỗi kiểu, lệch bit, chéo clock, lỗi logic
         │  (Chạy trong < 1 giây qua `rustc` & `cargo test`)
         ▼
  [2] TỔNG HỢP (Synthesis → Netlist cổng / LUT)   ◀── Vòng lặp tổ hợp, chốt (latch) ngoài ý muốn
         │  (Chuyển `if/match/adder` thành đồ thị LUT + FF, tối ưu cây logic)
         ▼
  [3] ĐẶT & NỐI DÂY (Place & Route — 15–45 phút!) ◀── Vi phạm định thời (Setup/Hold Timing Fail)
         │  (Giải bài toán tối ưu vị trí vật lý cho hàng trăm nghìn LUT + định tuyến dây)
         ▼
  [4] BITSTREAM (.bit nạp qua JTAG/Flash lên chip)◀── Lỗi vật lý: chân I/O, sụt áp, nhiễu EMI
```

Điểm mấu chốt của phương pháp thiết kế phần cứng hiện đại bằng Rust (`rust-hdl` / `rhdl` hay kiến trúc trong `ch67`) là **đẩy càng nhiều kiểm tra lên pha `[1]` càng tốt**:
- Những lỗi lệch độ rộng dây (nối thanh ghi `8` bit vào cổng `4` bit), nối nhầm dây giữa hai miền xung nhịp không đồng bộ (`ClkFast` sang `ClkSlow`), hay khởi tạo kích thước thanh ghi dịch bằng `0` bị `rustc` chặn đứng ngay lúc kiểm tra kiểu trong tích tắc.
- Những lỗi sai bảng chân trị, tràn số học, sai thứ tự cập nhật đồng thời hay vi phạm chuyển trạng thái FSM bị bắt sạch trong bài kiểm thử đơn vị tất định (`cargo test`) trước khi chạm vào công cụ tổng hợp nặng nề.
- Chỉ khi netlist đã được chứng minh không chứa vòng lặp tổ hợp (*DAG*) và đạt phân tích thời gian tĩnh dự kiến, mạch mới xuất sang Verilog để chạy tiếp pha Place & Route tốn hàng chục phút.

---

### 2. Logic Bốn Trạng thái (`0`/`1`/`X`/`Z`), Giá trị Điều khiển, Cổng Phổ dụng & Bảng tra cứu `LUT-4`/`LUT-6`

Một sai lầm thường gặp khi mô phỏng mạch số bằng phần mềm là dùng thẳng kiểu `bool` (`true`/`false`) của ngôn ngữ lập trình để biểu diễn dây điện. Kiểu `bool` chỉ biểu diễn được **hai trạng thái ổn định** sau khi chip đã reset hoàn chỉnh và không có lỗi nối dây. Trong thực tế điện tử số theo chuẩn **IEEE 1364**, một nút dây vật lý có tới **bốn trạng thái rời rạc** (`Signal` trong `ch67::logic`):

- **`Low` (`0`)**: Điện áp kéo chắc chắn xuống mức đất (`GND`, thường `0 V`).
- **`High` (`1`)**: Điện áp kéo chắc chắn lên mức nguồn (`VCC`, ví dụ `1.0 V` ở lõi FPGA).
- **`X` (*Unknown / Contention*)**: Trạng thái không xác định — xuất hiện khi flip-flop chưa nhận xung reset lúc cấp điện, khi quên nối dây đầu vào một cổng logic, hoặc khi hai nguồn điện trái ngược (`High` và `Low`) cùng đấu thẳng vào một dây gây ngắn mạch xung đột.
- **`Z` (*High-Impedance / Floating*)**: Trạng thái trở kháng cao — đầu ra của bộ đệm ba trạng thái (*tri-state buffer*) khi tín hiệu cho phép `enable == Low`, tương đương việc **nhấc hẳn phích cắm khỏi dây dẫn** để nhường đường cho thiết bị khác lái cùng đường bus dùng chung.

Để mô phỏng khớp tuyệt đối với hành vi vật lý của transistor trên silicon, các cổng logic phải xử lý `X` và `Z` theo **quy tắc giá trị điều khiển (*controlling value*)**:

| Cổng Logic | Giá trị điều khiển | Ví dụ rút gọn (`Short-Circuit`) | Lý do vật lý trên mạch transistor |
|---|---|---|---|
| **`AND`** | **`Low` (`0`)** | `and_gate(Low, X) == Low` · `and_gate(Low, Z) == Low` | Chỉ cần một nhánh kéo về `0`, đầu ra chắc chắn là `0` bất kể nhánh kia là gì. |
| **`OR`** | **`High` (`1`)** | `or_gate(High, X) == High` · `or_gate(High, Z) == High` | Chỉ cần một nhánh kéo lên `1`, đầu ra chắc chắn là `1` bất kể nhánh kia trôi nổi. |
| **`XOR`** | *Không có* | `xor_gate(Low, X) == X` · `xor_gate(High, Z) == X` | Phải biết chính xác **cả hai** đầu vào mới quyết định được hai bit có khác nhau hay không. |
| **`NOT`** | *Không có* | `not_gate(X) == X` · `not_gate(Z) == X` | Đưa một dây thả nổi `Z` hoặc chưa xác định `X` vào cổng đảo CMOS cho đầu ra lơ lửng `X`. |

Hiểu cơ chế giá trị điều khiển mang lại hai hệ quả thực hành cực kỳ quan trọng:
1. **Truy vết nguồn gốc lỗi `X` khi gỡ lỗi mạch**: Khi mô phỏng một netlist lớn gồm hàng nghìn cổng mà thấy đầu ra bị biến thành `X`, bạn hãy kiểm tra **những cổng không có giá trị điều khiển (`XOR`, `NOT`) và các flip-flop chưa `reset()`** trước tiên; ngược lại, một nhánh `AND` có đầu vào còn lại bằng `0` có thể vô tình che giấu tín hiệu `X` từ một nhánh bị quên nối dây cho tới tận khi tín hiệu cho phép bật lên `1`.
2. **Xung đột trên Bus Ba Trạng thái (`tri_buf` & `resolve_bus`)**: Trên một bus chia sẻ nhiều thiết bị ngoại vi, mỗi thiết bị đi qua một `tri_buf(enable, data)`. Khi chỉ có một thiết bị bật `enable = High` và các thiết bị khác đặt `enable = Low` (phát `Z`), hàm `resolve_bus` bỏ qua toàn bộ nguồn `Z` và truyền nguyên vẹn mức điện áp duy nhất đang lái dây. Nhưng nếu lỗi logic điều khiển khiến **hai bộ đệm cùng bật với mức ngược nhau (`[High, Low]`)**, dòng điện chạy thẳng từ nguồn `VCC` xuống đất `GND` qua hai transistor đang dẫn — `resolve_bus` lập tức trả về **`Signal::X`** báo hiệu ngắn mạch bus!

Trên nền tập cổng cơ bản, thiết kế số dựa vào hai viên gạch cấu trúc: **cổng phổ dụng `NAND`/`NOR`** và **bảng tra cứu `LUT-4`/`LUT-6`**. Mọi hàm Boolean bất kỳ đều có thể dựng hoàn toàn chỉ bằng cổng `NAND` (`not(a) = nand(a, a)`, `and(a, b) = not(nand(a, b))`, `or(a, b) = nand(not(a), not(b))`) hoặc `NOR`. Trên quy trình CMOS thật, cổng `NAND` 2 đầu vào chỉ cần `4` transistor (trong khi cổng `AND` cần `6` transistor vì thực chất là `NAND` ghép nối tiếp thêm một tầng `NOT`), nên các thư viện tế bào chuẩn ASIC thường chuyển toàn bộ biểu thức logic về cây `NAND`/`NOR`. Ngược lại, trên FPGA, trình tổng hợp ánh xạ biểu thức tổ hợp vào bảng tra cứu **`Lut4`** (`16` bit SRAM cho `4` đầu vào) hoặc **`Lut6`** (`64` bit SRAM cho `6` đầu vào). Một điểm tinh tế trong `ch67::logic::eval_lut_table` là cách đánh giá `LUT` bằng **khai triển Shannon trên trạng thái 4 giá trị**: nếu một bảng `Lut4` cài hàm tổng bộ cộng 3 biến `a ^ b ^ cin` (chân thứ 4 không dùng tới), khi chân thứ 4 nhận giá trị `X`, vòng lặp quét tất cả các hàng tương thích trong `16` hàng của bảng tra nhận thấy cả hai hàng ứng với chân thứ 4 bằng `0` và `1` đều trả về kết quả giống hệt nhau — nên `Lut4::eval` trả về đáp số nhị phân chính xác (`Low`/`High`) thay vì lan truyền `X` một cách bi quan vô lý!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết của bạn về logic 4 trạng thái, điều khiển bus và LUT FPGA qua ba câu hỏi sau:

1. Xét hàm `mux2(sel, when0, when1)` được cài bằng biểu thức cổng `or_gate(and_gate(not_gate(sel), when0), and_gate(sel, when1))`. Điều gì xảy ra khi `sel = Low`, `when0 = High`, nhưng nhánh không được chọn `when1 = X`? Còn trường hợp `sel = X`, `when0 = High`, `when1 = High` thì sao?
2. Trên một bus dữ liệu có ba thiết bị cùng nối vào dây chung thông qua `tri_buf`. Thiết bị 1 đang xuất `Z`, thiết bị 2 xuất `High`, thiết bị 3 xuất `High`. Hàm `resolve_bus` trả về gì? Nếu thiết bị 3 đổi sang `Low` thì kết quả đổi thế nào?
3. Một hàm logic `4` biến $f(a, b, c, d) = a \land b$ được nạp vào `Lut4`. Nếu truyền đầu vào `[Low, X, X, X]`, `Lut4::eval` trong `ch67` trả về `Low` hay `X`? Vì sao?

- **Phân tích**:
  1. Khi `sel = Low`: `not_gate(Low) = High`, nên nhánh 0 cho `and_gate(High, High) = High`; trong khi nhánh 1 cho `and_gate(Low, X) = Low` nhờ giá trị điều khiển `0` của cổng AND! Cuối cùng `or_gate(High, Low) = High` — nhánh không chọn đang `X` không làm hỏng kết quả. Tuy nhiên, khi `sel = X` và cả `when0 = High, when1 = High`: `not_gate(X) = X`, hai nhánh AND đều trả `X`, và `or_gate(X, X) = X` mặc dù về mặt toán học cả hai nhánh đều bằng `1`. Đây chính là ví dụ kinh điển của **bi quan `X` (*X-pessimism*)** ở mức cổng logic rời rạc!
  2. Khi thiết bị 2 và 3 đều xuất `High` (cùng mức logic) còn thiết bị 1 xuất `Z`, không có xung đột điện áp trái dấu trên dây nên `resolve_bus` trả về `High`. Ngược lại, khi thiết bị 2 kéo `High` còn thiết bị 3 kéo `Low`, hai transistor nguồn và đất đối đầu trực tiếp tạo xung đột bus (*bus contention*), nên `resolve_bus` trả về **`Signal::X`**.
  3. Trả về **`Signal::Low`**. Với $f(a, b, c, d) = a \land b$, tất cả `8` ô trong bảng `init` ứng với `a = 0` (`idx` chẵn từ `0` đến `14` có bit `0` bằng `0`) đều mang giá trị bit `0`. Khi đầu vào là `[Low, X, X, X]`, `eval_lut_table` kiểm tra cả `8` hàng tương thích có bit `0` bằng `0`: toàn bộ đều có bit ra `0` (`seen_low = true, seen_high = false`), nên kết quả chắc chắn là `Low` — phản ánh đúng giá trị điều khiển ngay trong bảng LUT!
</details>

---

### 3. Bus Định Chiều Rộng Tĩnh `Bits<W>`, Mạch Tổ Hợp & Đánh Đổi Diện Tích–Tốc Độ (`Ripple-Carry` vs `Kogge–Stone`)

Trong Verilog và VHDL truyền thống, một trong những nguồn lỗi âm thầm phổ biến nhất là **tự động cắt cụt hoặc mở rộng độ rộng dây (*implicit width truncation / extension*)**: nếu bạn khai báo một dây `wire [7:0] sum;` rồi gán vào cổng `output [3:0] out = sum;`, nhiều trình tổng hợp chỉ phát một dòng cảnh báo nhỏ giữa hàng nghìn dòng log và âm thầm vứt bỏ `4` bit cao nhất. Trên ngôn ngữ phần mềm tổng quát, lỗi này tương đương việc gán thẳng `u16` vào `u8` không ép kiểu — điều mà Rust từ chối thẳng thừng bằng lỗi lệch kiểu.

Crate `ch67::bits` mang sự nghiêm ngặt đó vào thiết kế phần cứng thông qua kiểu tổng quát hằng **`Bits<const W: usize>`** (mô phỏng trực tiếp cơ chế `Bits<N>` của `rhdl`), giữ một giá trị `raw: u64` bên dưới nhưng khóa chặt độ rộng `W` bit (`1 <= W <= 64`) vào tham số kiểu ở thời gian biên dịch:

```text
MÔ HÌNH KIỂM SOÁT ĐỘ RỘNG TĨNH & QUYỀN SỞ HỮU CỦA `Bits<const W: usize>` (`ch67::bits`)
───────────────────────────────────────────────────────────────────────────────────────────────

   let byte_a: Bits<8> = Bits::<8>::checked_new(200)?;   // OK: 200 <= 255 (2^8 - 1)
   let bad:    Bits<4> = Bits::<4>::checked_new(200)?;   // Runtime Err(BitWidthOverflow { 200, 4 })
   let zero:   Bits<0> = Bits::<0>::ZERO;                // ❌ COMPILE ERROR E0080! (const assert!)

   let w4: Bits<4> = byte_a;                             // ❌ COMPILE ERROR E0308!
                                                         //    expected `Bits<4>`, found `Bits<8>`

   // Muốn đổi chiều rộng, BẮT BUỘC gọi tường minh trên mặt chữ:
   let wide:   Bits<12> = byte_a.resize();               // Zero-extend: 200 -> Bits<12>(200)
   let low4:   Bits<4>  = byte_a.slice::<0, 4>()?;       // Slice [0..4): 200 (0xC8) -> Bits<4>(8)
```

Cách thiết kế này giải quyết triệt để hai lớp rủi ro trong RTL:
- **Chặn biên `0` và `> 64` ngay khi đơn hình hóa (*monomorphization*)**: Biểu thức hằng `const VALID_WIDTH: () = assert!(W >= 1 && W <= 64)` được gắn vào `Bits::ZERO` và `Bits::mask()`. Bất kỳ đoạn mã nào cố khởi tạo `Bits::<0>` hay `Bits::<128>` sẽ kích hoạt trình đánh giá hằng của `rustc` thất bại ngay với mã lỗi **`E0080`** trước khi một dòng mã thực thi nào được sinh ra.
- **Tách rạch ròi cắt cụt chủ đích (`wrapping_new`, `resize`, `slice`) với gán nhầm kiểu**: Muốn ghép hoặc cộng hai bus, cả hai toán hạng bắt buộc có cùng `W`; khi cần hạ độ rộng xuống bus nhỏ hơn, lập trình viên phải gọi tường minh `.resize::<M>()` hoặc `.slice::<OFFSET, OUT>()` — biến mọi phép cắt bit thành quyết định có ý thức và tự ghi tài liệu ngay trên chữ ký hàm.

Khi đã có đơn vị dây và bus an toàn, bài toán trung tâm tiếp theo của thiết kế mạch tổ hợp là **đánh đổi giữa diện tích silicon (`gate_count`) và độ sâu chuỗi cổng (`gate_depth`)**. Không có minh họa nào sắc nét hơn khi đặt hai kiến trúc **bộ cộng 8 bit** cạnh nhau trên cùng một bài toán cộng `a + b`:

1. **Bộ cộng Nhớ Nối Tiếp (`Ripple-Carry Adder` — `ripple_adder_8bit`)**:
   Ghép `8` bộ cộng toàn phần (`full_adder`) nối tiếp nhau. Mỗi `full_adder` gồm `2` cổng `XOR`, `2` cổng `AND` và `1` cổng `OR` (`5` cổng tổng cộng, với đường nhớ đi qua `3` tầng cổng logic). Cổng thấp nhất (`bit 0`) tính xong bit nhớ `c[1]`, rồi `bit 1` mới tính được `c[2]`, cứ thế chảy nối tiếp tới `bit 7`. Tổng diện tích cực gọn: chỉ **`40` cổng 2 đầu vào**, nhưng **độ sâu đường tới hạn lên tới `24` tầng cổng** (`O(n)` theo số bit $n$). Với bộ cộng `64` bit, tín hiệu nhớ phải bò qua chuỗi `192` tầng cổng liên tiếp — trở thành nút thắt chặn đứng tần số xung nhịp của cả CPU!
2. **Bộ cộng Tiền tố Song song Kogge–Stone (`lookahead_adder_8bit`)**:
   Thay vì chờ bit nhớ chảy qua từng bit, tại tầng `0` mọi vị trí bit `i` tính đồng thời hai tín hiệu **Sinh nhớ (*Generate*)** $G_i = a_i \land b_i$ và **Truyền nhớ (*Propagate*)** $P_i = a_i \oplus b_i$. Phép gộp khoảng bit $(G_{\text{hi}}, P_{\text{hi}}) \circ (G_{\text{lo}}, P_{\text{lo}}) = (G_{\text{hi}} \lor (P_{\text{hi}} \land G_{\text{lo}}),\, P_{\text{hi}} \land P_{\text{lo}})$ có **tính kết hợp (*associative*)** ([Chương 18](./chuong_18.md)), cho phép tính trước các bit nhớ theo cấu trúc cây nhị phân tăng gấp đôi bước nhảy (`stride = 1, 2, 4`) chỉ trong $\log_2(8) = 3$ tầng tiền tố!

```text
CÂY TIỀN TỐ SONG SONG KOGGE–STONE 8 BIT (ĐỘ SÂU `8` TẦNG vs `24` TẦNG CỦA RIPPLE-CARRY)
───────────────────────────────────────────────────────────────────────────────────────────────

   Bit i:      7      6      5      4      3      2      1      0
   Tầng 0:    (G,P)  (G,P)  (G,P)  (G,P)  (G,P)  (G,P)  (G,P)  (G,P)   ← 16 cổng (1 tầng: G=a&b, P=a^b)
               │ ╲    │ ╲    │ ╲    │ ╲    │ ╲    │ ╲    │ ╲    │
   Tầng 1      ●──┴───●──┴───●──┴───●──┴───●──┴───●──┴───●──────┘      ← bước 1 (2 tầng: AND + OR)
   (stride=1)  │   ╲  │   ╲  │   ╲  │   ╲  │   ╲  │   ╲  │      │
   Tầng 2      ●────┴─●────┴─●────┴─●────┴─●────┴─●──────┘      │      ← bước 2 (2 tầng: AND + OR)
   (stride=2)  │     ╲│     ╲│     ╲│     ╲│      │             │
   Tầng 3      ●──────┴──────●──────┴──────●──────┴──────●      │      ← bước 4 (2 tầng: AND + OR)
   (stride=4)  │             │             │             │      │
               ▼             ▼             ▼             ▼      ▼
   Carry Out: c8     c7     c6     c5     c4     c3     c2     c1      ← CỘNG TỔNG: sum[i] = P0[i] ^ c[i]
                                                                          (1 tầng XOR cuối = tổng 8 tầng!)

   SO SÁNH ĐỊNH LƯỢNG TRÊN CÙNG CHỨC NĂNG CỘNG 8 BIT (65.536 TỔ HỢP ĐẦU VÀO GIỐNG NHAU TUYỆT ĐỐI):
   ┌───────────────────────────┬────────────┬──────────────┬────────────────────────────────────┐
   │ Kiến trúc bộ cộng         │ Độ sâu     │ Số cổng      │ Đánh đổi phần cứng                 │
   ├───────────────────────────┼────────────┼──────────────┼────────────────────────────────────┤
   │ Ripple-Carry (`8` FA)     │ `24` tầng  │ `40` cổng    │ Siêu nhỏ gọn, chậm tuyến tính O(n) │
   │ Kogge–Stone Lookahead     │  `8` tầng  │ `68` cổng    │ Nhanh gấp ~3×, tốn ~1.7× cổng+dây  │
   └───────────────────────────┴────────────┴──────────────┴────────────────────────────────────┘
```

Cấu trúc Kogge–Stone làm lộ rõ bài học trung tâm của kiến trúc phần cứng: **cùng một hàm toán học $(a + b) \bmod 256$ nhưng tồn tại vô số cấu trúc mạch nằm trên đường cong đánh đổi Diện tích – Tốc độ – Năng lượng**. Trong thực tế thiết kế FPGA, các hãng bán dẫn còn đi xa hơn nữa: họ đúc sẵn **dây truyền nhớ nhanh chuyên dụng (*dedicated fast carry chain*, ví dụ `CARRY4`/`CARRY8` trên Xilinx/AMD)** nối thẳng dọc các Logic Slice với độ trễ chỉ vài chục pico-giây, giúp mạch cộng nối tiếp kích thước nhỏ vẫn chạy được hàng trăm MHz mà không cần đốt quá nhiều LUT cho cây Kogge–Stone, trừ những bộ cộng siêu rộng hoặc bộ cộng dấu phẩy động tùy biến.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng các chi tiết về `Bits<W>` và kiến trúc bộ cộng song song:

1. Tại sao trong `ch67::bits`, gọi `Bits::<0>::checked_new(0)` hoặc `Bits::<65>::ZERO` bị từ chối ở **thời gian biên dịch** (`E0080`) thay vì đợi lúc chạy mới trả về `Err(...)`?
2. Trong `lookahead_adder_8bit`, tại sao ở Tầng tiền tố 1 (`stride = 1`), ta vẫn cập nhật `p1[i] = p[i] && p[i - 1]` cho `i >= 2` mà lại giữ nguyên `p1[1]` hoặc không cần tính `p1[1]` cho các tầng sau?
3. Với bộ cộng 8 bit, bộ kiểm thử `ripple_and_kogge_stone_agree_across_all_65536_inputs` kiểm tra vét cạn toàn bộ $2^8 \times 2^8 = 65\,536$ cặp đầu vào trong vài mili-giây. Tại sao chiến lược vét cạn đó trở nên bất khả thi với bộ cộng `64` bit, và kỹ sư phần cứng thay thế bằng phương pháp gì?

- **Phân tích**:
  1. Vì độ rộng bit `W` là hằng số cấu trúc của phần cứng (`const W: usize`), không có dây vật lý nào rộng `0` bit và thanh ghi lõi chứa giá trị `raw` là `u64` (`64` bit). Khẳng định hằng `const VALID_WIDTH: () = assert!(W >= 1 && W <= 64)` buộc trình biên dịch đánh giá ngay lúc đơn hình hóa kiểu `Bits<W>`: mọi cấu hình dây sai bị loại vĩnh viễn ở bước biên dịch mà không tốn một byte mã kiểm tra lúc chạy.
  2. Bởi vì ở vị trí `bit 0`, đầu vào nhớ ban đầu `carry_in = 0` nên bit `0` và tổ hợp `[1:0]` không phụ thuộc vào bit nhớ từ ngoài đưa vào (`g1[1]` đã là giá trị sinh nhớ tuyệt đối của cặp `[1:0]`, không bao giờ cần truyền tiếp một `carry_in` phía dưới `bit 0` nữa!). Tương tự ở Tầng 2 (`stride = 2`), các vị trí `i < 4` đã hoàn tất tính carry tuyệt đối tới tận `bit 0` nên chỉ `i >= 4` mới cần truyền `p2[i]` lên Tầng 3.
  3. Toàn bộ không gian đầu vào của bộ cộng `64` bit là $2^{64} \times 2^{64} = 2^{128} \approx 3.4 \times 10^{38}$ cặp — ngay cả khi mô phỏng `1` nghìn tỷ cặp mỗi giây thì vẫn mất hàng tỷ lần tuổi vũ trụ! Đối với mạch rộng, kỹ sư kết hợp ba lớp kiểm chứng ([Chương 55](./chuong_55.md)): kiểm thử các giá trị biên hiểm hóc (*corner cases* như toàn `1`, tràn bit `31 -> 32`, `0 + MAX`), kiểm thử ngẫu nhiên có định hướng (*constrained random / property-based testing*), và **kiểm chứng tương đương hình thức (*formal equivalence checking* dùng SAT/SMT solver)** để chứng minh toán học hai kiến trúc tương đương trên mọi $2^{128}$ tổ hợp!
</details>

---

### 4. Mạch Tuần Tự Đồng Bộ, Ngữ Nghĩa Cập Nhật Đồng Thời, FSM An Toàn & Typestate Miền Xung Nhịp (CDC)

Mạch tổ hợp không có trí nhớ: ngay khi đầu vào thay đổi, đầu ra lập tức trôi theo sau một khoảng trễ truyền cổng. Để xây dựng bộ đếm, giao thức truyền tin SPI/UART, hay máy trạng thái điều khiển, hệ thống số cần **mạch tuần tự (*sequential logic*)** có khả năng giữ giá trị qua nhiều chu kỳ xung nhịp thông qua phần tử nền tảng là **Flip-Flop D (`FlipFlopD`)**.

Giữa hai sườn lên của xung nhịp, đầu vào `D` có thể nhấp nháy thay đổi hàng chục lần do các nhánh tổ hợp có độ dài đường đi khác nhau (*glitch*); `FlipFlopD` hoàn toàn phớt lờ những biến động đó và chỉ **chụp chốt đúng giá trị tại sườn lên xung nhịp** với hai điều kiện vật lý bắt buộc: tín hiệu `D` phải giữ ổn định tối thiểu khoảng $T_{\text{setup}}$ **trước** sườn lên và $T_{\text{hold}}$ **sau** sườn lên, để sau khoảng $T_{\text{clk-q}}$ giá trị mới xuất hiện ổn định ở đầu ra `Q`. Khi mới cấp điện chưa qua xung `reset()`, phần tử `FlipFlopD::new()` khởi tạo với `q = Signal::X` phản ánh điện áp ngẫu nhiên chưa xác định trên thanh ghi thật; nếu gọi `FlipFlopD::try_bool("...")` trước khi reset, hệ thống lập tức trả `Err(HardwareError::UninitializedRegister)` thay vì âm thầm coi trạng thái chưa khởi tạo là `false`.

Ở cấp độ nhiều thanh ghi nối tiếp nhau như `ShiftRegister<const N: usize>`, mô phỏng phần cứng bằng phần mềm vấp phải một cạm bẫy tinh vi gọi là **ngữ nghĩa gán không chặn đồng thời (*non-blocking assignment — NBA*)**:

```text
CẠM BẪY CẬP NHẬT ĐỒNG THỜI TRONG THANH GHI DỊCH 4 TẦNG (`ShiftRegister<4>`)
───────────────────────────────────────────────────────────────────────────────────────────────
   Trạng thái trước sườn lên xung nhịp:  flops = [ F0=High,  F1=Low,   F2=Low,   F3=Low ]
   Đầu vào mới tại sườn lên:             input = Low

   ❌ MÔ PHỎNG SAI (Vòng lặp xuôi `for i in 1..4` — giống phép gán chặn `=` trong Verilog):
      • Bước i=1: F1 nhận F0 cũ (High)     → flops = [High, High, Low, Low]
      • Bước i=2: F2 đọc F1 VỪA GHI ĐÈ!!    → flops = [High, High, High, Low]
      • Bước i=3: F3 đọc F2 VỪA GHI ĐÈ!!    → flops = [High, High, High, High]
      • F0 = input (Low)                    → flops = [Low,  High, High, High] 💥 SAI BÉT!
      => Cả thanh ghi dịch 4 chu kỳ sụp đổ thành một ống dẫn tức thì làm sai lệch toàn bộ SPI/UART!

   ✅ MÔ PHỎNG ĐÚNG (Vòng lặp ngược `for i in (1..4).rev()` — giống phép gán đồng thời `<=`):
      • Bước i=3: F3 đọc F2 cũ (Low)        → F3 = Low
      • Bước i=2: F2 đọc F1 cũ (Low)        → F2 = Low
      • Bước i=1: F1 đọc F0 cũ (High)       → F1 = High
      • Cuối cùng: F0 nhận input (Low)      → flops = [Low, High, Low, Low]    ✅ CHÍNH XÁC!
```

Khi mở rộng lên **Máy trạng thái hữu hạn (*Finite State Machine — FSM*)** như `TrafficController`, các kỹ sư tách bạch rạch ròi giữa **thanh ghi trạng thái** (nằm trong flip-flop: `state`, `counter`) và **mạch tổ hợp tính trạng thái kế tiếp**. Thiết kế theo mô hình **Moore** (đầu ra phụ thuộc *chỉ* vào trạng thái đã đăng ký trong flip-flop, thay vì phụ thuộc trực tiếp vào tín hiệu đầu vào như mô hình Mealy) bảo đảm đèn giao thông hoặc chân điều khiển ngoại vi không bao giờ bị nhiễu gai điện áp (*glitch-free*) khi cảm biến bên ngoài rung động. Mọi chuyển dịch trạng thái có thể được kiểm chứng bất biến bằng thuộc tính `TrafficController::is_legal_transition(prev, next)` trên hàng trăm chu kỳ liên tiếp, bảo đảm đèn không bao giờ nhảy thẳng từ `Green` sang `Red` bỏ qua pha đệm `Amber`.

Thế nhưng lỗi nguy hiểm nhất trong các hệ thống FPGA đa tốc độ — ví dụ nhận gói tin từ bộ thu Ethernet `250 MHz` (`ClkFast`) rồi xử lý trên lõi điều khiển `50 MHz` (`ClkSlow`) — là **truyền thẳng một dây tín hiệu qua ranh giới hai miền xung nhịp khác nhau**. Trong Verilog truyền thống, cả `clk_fast` và `clk_slow` đều chỉ là kiểu `wire` 1 bit vô danh: trình tổng hợp hoàn toàn im lặng khi bạn viết `assign slow_sig = fast_sig & slow_enable;` — tạo ra một lỗ hổng siêu ổn định (*metastability*) ngẫu nhiên ngoài thực địa.

Crate `ch67::cdc` biến quy tắc an toàn miền xung nhịp thành **hợp đồng bất biến lúc biên dịch bằng Typestate và Trait Niêm phong (*Sealed Trait*)** ([Chương 20](./chuong_20.md)):

```text
VẾT QUYỀN SỞ HỮU [R W O] & BẢO VỆ MIỀN XUNG NHỊP CỦA `DomainSignal<D, T>` (`ch67::cdc`)
───────────────────────────────────────────────────────────────────────────────────────────────

   1. Khởi tạo ở hai miền rời nhau (dùng `PhantomData<D>`, size_of == size_of::<T>() = 1 byte!):
      let req_fast: DomainSignal<ClkFast, Signal> = DomainSignal::new(Signal::High);  // [R - O]
      let en_slow:  DomainSignal<ClkSlow, Signal> = DomainSignal::new(Signal::High);  // [R - O]

   2. Kết hợp trực tiếp hai dây khác miền:
      combine_in_domain(req_fast, en_slow, and_gate);
      // ❌ COMPILE ERROR E0308: expected `DomainSignal<ClkSlow, Signal>`, found `DomainSignal<ClkFast, Signal>`!
      //    Không một xung điện bất đồng bộ nào lọt qua được pha kiểm tra kiểu của rustc!

   3. Cầu nối hợp lệ duy nhất — Bộ đồng bộ Hai tầng (`TwoFlopSynchronizer<ClkFast, ClkSlow>`):
      sync.reset();  // Bắt buộc đưa stage1, stage2 từ Signal::X về Signal::Low
      let s1 = sync.tick_dst(req_fast);   // Chu kỳ Dst #1: stage1 chốt req_fast (có thể siêu ổn định),
                                          //                stage2 xuất giá trị cũ an toàn (`Low`)
      let s2 = sync.tick_dst(req_low);    // Chu kỳ Dst #2: stage1 có trọn 1 chu kỳ để ổn định điện áp,
                                          //                stage2 xuất bản sao sạch `High` ở miền ClkSlow!
```

Tại sao cần tới **hai** tầng flip-flop (`stage1` rồi `stage2`) thay vì một tầng? Nếu chỉ dùng một flip-flop ở miền đích, khi tín hiệu đầu vào vi phạm $T_{\text{setup}}/T_{\text{hold}}$ khiến `stage1` rơi vào trạng thái siêu ổn định, đầu ra lơ lửng đó sẽ chạy thẳng vào các cổng tổ hợp phía sau trong miền `ClkSlow` và gây sụp đổ logic! Đặt thêm `stage2` phía sau tạo ra **cả một chu kỳ đồng hồ `ClkSlow`** cho `stage1` kịp hội tụ dứt khoát về `0` hoặc `1` theo phân phối mũ *MTBF* (*Mean Time Between Failures* tăng từ vài giây lên hàng triệu năm) trước khi `stage2` chụp mẫu sạch sẽ. Tuy nhiên, cần khắc ghi một giới hạn vật lý quan trọng: **`TwoFlopSynchronizer` chỉ an toàn cho tín hiệu điều khiển đơn bit thay đổi chậm**, tuyệt đối không dùng các bộ 2-FF rời rạc để đưa một **bus dữ liệu nhiều bit nhị phân** (như `0111 -> 1000`) qua hai miền xung nhịp vì mỗi bit có thể đến lệch nhau một chu kỳ tạo thành giá trị ma (`1111` hoặc `0000`) — với bus nhiều bit, phần cứng bắt buộc dùng **mã Gray (*Gray code*)** kết hợp **FIFO bất đồng bộ (*Async FIFO*)** hoặc giao thức bắt tay req/ack!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy suy luận ba tình huống thực chiến trên mạch tuần tự và đồng bộ miền xung nhịp:

1. Một kỹ sư quên gọi `sr.reset()` trên `ShiftRegister<4>`, sau đó đẩy liên tiếp `[High, High, High, High]` vào `sr.rising_edge(...)`. Ở các chu kỳ thứ 1, 2, 3 và 4, giá trị trả về lần lượt là gì?
2. Trong `TrafficController`, tại sao đèn thực tế không chuyển trực tiếp từ `Red` sang `Green` và từ `Green` sang `Red`, và hàm `is_legal_transition` đóng vai trò gì trong mô hình kiểm chứng phần cứng?
3. Giả sử bạn có một bộ đếm 4 bit ở miền `ClkFast` đang tăng từ `7` (`0b0111`) lên `8` (`0b1000`), và bạn nối `4` bộ `TwoFlopSynchronizer` song song cho từng bit để đọc sang miền `ClkSlow`. Lỗi phần cứng nào vẫn có thể xảy ra ở miền `ClkSlow` ngay cả khi cả `4` bộ đồng bộ đều hoạt động hoàn hảo?

- **Phân tích**:
  1. Trước khi reset, cả 4 tầng chứa `[X, X, X, X]`. Khi đẩy `High` ở chu kỳ 1, giá trị `High` mới chỉ vào `flops[0]`, còn `flops[3]` nhận `flops[2]` cũ là **`X`**. Tương tự ở chu kỳ 2 và 3, `flops[3]` lần lượt xuất ra **`X`** và **`X`**. Chỉ tới chu kỳ thứ 4, bit `High` đầu tiên mới dịch tới `flops[3]` và xuất ra **`High`**! Nếu phía sau dùng kết quả chu kỳ 1–3 trước khi reset xong, toàn bộ mạch nhận trạng thái `X`.
  2. Trong giao thông thật, pha `Amber` (vàng) và `RedAmber` (hoặc khoảng đệm toàn đỏ) là vùng chuyển tiếp an toàn về vật lý cho xe đang đi qua ngã tư; về mặt kỹ thuật kiểm chứng, `is_legal_transition` đóng vai trò **bất biến an toàn (*safety invariant / SVA assertion*)** kiểm tra mọi cặp `(trạng thái cũ, trạng thái mới)` không bao giờ rơi vào cạnh chuyển cấm — tương đương quy tắc thiết kế trong [Chương 20](./chuong_20.md) nhưng thực thi bằng kiểm thử chu kỳ.
  3. Khi giá trị đổi từ `0111` sang `1000`, cả **4 bit đều lật cùng lúc**. Vì độ dài dây PCB/routing fabric khác nhau vài chục pico-giây và độ nhạy lấy mẫu của 4 `stage1` không giống nhau tuyệt đối, sườn xung `ClkSlow` có thể bắt trúng khoảnh khắc bit 3 đã lên `1` nhưng các bit `2, 1, 0` vẫn giữ `1` — kết quả miền `ClkSlow` đọc được số **`1111` (`15`)** hoặc **`0000` (`0`)**, nhảy vọt sai hoàn toàn khỏi `7` hay `8`! Đó là lý do các bộ đếm qua miền xung nhịp trong Async FIFO bắt buộc phải chuyển sang **mã Gray** (hai số liên tiếp chỉ đổi đúng `1` bit duy nhất).
</details>

---

### 5. Đường Ống (Pipeline), Áp Lực Ngược `Valid`/`Ready`, Phân Tích Thời Gian Tĩnh (STA) & Sinh Mã Verilog

Khi một chuỗi tính toán tổ hợp dài hơn chu kỳ đồng hồ mục tiêu — ví dụ tổng độ trễ đi qua các cổng bằng `8 ns` cộng thêm thời gian thiết lập thanh ghi `0.5 ns`, khiến tần số tối đa $f_{\max} = \frac{1}{8.5\text{ ns}} \approx 117.6\text{ MHz}$ — kỹ sư phần cứng không thể chỉ "tăng xung nhịp" như ép xung phần mềm, vì sườn xung tiếp theo sẽ chụp giá trị khi tín hiệu điện áp chưa kịp chạy tới đích! Giải pháp chuẩn mực là **chia đường ống (*pipelining*)**: chèn thêm các tầng thanh ghi flip-flop vào giữa chuỗi cổng dài.

Nếu ta chẻ khối tổ hợp `8 ns` thành `4` tầng cân đối (mỗi tầng `2 ns`), chu kỳ tối thiểu giảm từ `8.5 ns` xuống còn `2.5 ns`, đẩy tần số xung nhịp tối đa tăng vọt lên **`400 MHz`**. Tuy nhiên, hai đại lượng **Độ trễ (*Latency*)** và **Thông lượng (*Throughput*)** tách biệt hoàn toàn:

| Chỉ số | Mạch KHÔNG đường ống (`run_unpipelined`, `stages = 5`) | Mạch CÓ đường ống (`run_pipelined`, `stages = 5`) | Ý nghĩa thực tiễn |
|---|---|---|---|
| **Độ trễ một phần tử (*Latency*)** | `5` chu kỳ (tính trọn `5` pha cho phần tử đầu trước khi nạp phần tử 2) | **`5` chu kỳ** (phần tử đầu vẫn phải đi qua đủ `5` tầng thanh ghi) | Đường ống **không** rút ngắn thời gian hoàn thành một gói đơn lẻ (thậm chí hơi tăng do chi phí $T_{\text{clk-q}} + T_{\text{setup}}$ của mỗi tầng thanh ghi thêm vào). |
| **Tổng chu kỳ cho `100` phần tử** | `500` chu kỳ (`100 × 5`) | **`105` chu kỳ** (`5` chu kỳ đổ đầy + `100` nhịp ra) | Nhờ `5` phần tử khác nhau nằm đồng thời ở `5` tầng, sau giai đoạn khởi động, cứ mỗi chu kỳ lại có `1` kết quả ra lò! |
| **Thông lượng ổn định (*Throughput*)** | `1 / 5 = 0.2` kết quả / chu kỳ | **`1.0` kết quả / chu kỳ** (tăng gấp `5×`) | Đây là bí quyết cốt lõi đứng sau mọi CPU siêu vô hướng, GPU xử lý điểm ảnh và card mạng 400 Gbps. |

Tuy nhiên, đường ống lý tưởng không bao giờ đình trệ chỉ tồn tại trên giấy. Trong một con chip thật — chẳng hạn card mạng đẩy gói tin qua đường ống xử lý vào bộ nhớ đệm đang gần đầy — đầu ra cuối đường ống có lúc phải kéo tín hiệu **`out_ready = false`** để báo hiệu *"tạm dừng nhận dữ liệu, kho đã chật!"*. Nếu đường ống chỉ biết đẩy tiến lên một cách mù quáng mỗi chu kỳ, các gói tin ở tầng cuối sẽ bị ghi đè mất dấu vết.

Chuẩn công nghiệp trên FPGA (như giao thức **AXI4-Stream** của ARM/AMD) giải quyết bài toán này bằng **bắt tay hai dây `Valid` / `Ready` kèm áp lực ngược (*backpressure*)**, được mô hình hóa trong `ch67::pipeline::HandshakePipeline`:

```text
ÁP LỰC NGƯỢC ĐÀN HỒI (`Valid` / `Ready` BUBBLE-COLLAPSING) TRONG `HandshakePipeline` (3 TẦNG)
───────────────────────────────────────────────────────────────────────────────────────────────

   Chu kỳ t (out_ready = true):   [Stage 0: 30] ──► [Stage 1: None] ──► [Stage 2: 10] ──► XUẤT `10`
                                  (in_ready = true vì toàn bộ có thể trượt tiến 1 bước)

   Chu kỳ t+1 (out_ready = false): đầu cuối ĐÌNH TRỆ (`ready = 0`)!
                                  [Stage 0: 40] ──► [Stage 1: 30]   ──► [Stage 2: 20] (GIỮ NGUYÊN!)
                                  • `Stage 2` chứa `20` bị kẹt lại vì `out_ready = false`.
                                  • NHƯNG `Stage 1` đang trống (`None`), nên `30` từ `Stage 0` vẫn
                                    DỒN KHÍT được vào `Stage 1`, và `in_ready` vẫn bằng `true` nhận `40`!

   Chu kỳ t+2 (out_ready = false): cả 3 tầng ĐỀU ĐẦY KÍN (`[40, 30, 20]`) và `out_ready = false`!
                                  • `can_move[2] = false`, `can_move[1] = false`, `can_move[0] = false`
                                  • `in_ready` TỰ ĐỘNG HẠ XUỐNG `false`! Nguồn phát dừng nạp `50`,
                                    bảo toàn 100% dữ liệu không rơi rớt, không trùng lặp!
```

Cuối cùng, toàn bộ mạch tổ hợp được biểu diễn thành một **Đồ thị Có hướng Không Chu trình (*DAG*)** trong `ch67::netlist::Circuit`. Khác với danh sách nối lỏng lẻo cho phép tạo vòng lặp tổ hợp ngầm, `Circuit::topological_order` chạy **thuật toán sắp xếp tô-pô Kahn** để chứng thực hai bất biến đồng thời: mọi tham chiếu chỉ số đều nằm trong biên `0..nodes.len()`, và không tồn tại bất kỳ chu trình khép kín nào (`HardwareError::CombinationalLoop`). Khi đồ thị được xác nhận là DAG hợp lệ:
- **`try_simulate`** duyệt các nút theo đúng thứ tự tô-pô Kahn (nút nguồn luôn được tính trước nút đích, ngay cả khi thứ tự chèn vào mảng `nodes` bị xáo trộn).
- **`timing_report`** thực hiện **Phân tích Thời gian Tĩnh (*Static Timing Analysis — STA*)**: tính thời điểm đến cộng dồn bằng đơn vị pico-giây (`ps`) qua từng nút trên đường dài nhất (`combinational_ps`), cộng thêm chi phí lật flip-flop `setup_plus_clk_q_ps` để suy ra chu kỳ xung nhịp tối thiểu và tần số trần lý thuyết:
  $$T_{\min} = T_{\text{comb, max}} + (T_{\text{clk-q}} + T_{\text{setup}}), \qquad f_{\max}\text{ (MHz)} = \frac{10^6}{T_{\min}\text{ (ps)}}$$
- **`to_verilog`** kiểm tra tên định danh hợp lệ chuẩn Verilog-2001 và sinh ra mô-đun phần cứng hoàn chỉnh (`module ... (input wire ..., output wire ...); assign ... endmodule`) sẵn sàng đưa vào Vivado, Quartus hoặc trình tổng hợp mã nguồn mở Yosys + nextpnr.

---

### 6. Đối Chiếu Liên Ngôn Ngữ & Chuẩn Mực Rust 2024 (*Effective Rust*)

Khi đưa cùng một bài toán thiết kế mạch số — kiểm soát độ rộng bus, bảo vệ miền xung nhịp, mô phỏng chu kỳ đồng bộ và sinh RTL tổng hợp — sang ba hệ sinh thái phổ biến hiện nay (`C/C++` cho mô phỏng/HLS, `Python/JS/Go` đại diện cho các DSL sinh phần cứng như Amaranth/MyHDL, và `Rust 2024`), ranh giới giữa phát hiện lỗi sớm lúc biên dịch và trả giá lúc tổng hợp hiện lên rõ rệt:

| Khía cạnh kỹ thuật | `C / C++ (SystemC / HLS / Verilator)` | `Python / JS / Go (Amaranth / MyHDL / Bộ sinh Verilog)` | `Rust 2024 (RHDL / Kiểu tĩnh trong ch67)` |
|---|---|---|---|
| **Kiểm soát chiều rộng Bit & Bus (`W` bit)** | Kiểu số nguyên `ap_uint<W>` trong HLS bắt phần lớn phép gán, nhưng nối dây con trỏ hoặc ép kiểu C-style vẫn có thể cắt bit âm thầm hoặc gây *UB*. | Độ rộng bit chỉ được kiểm tra ở **thời gian chạy** khi kịch bản Python/JS dựng cây AST (`elaboration`); lỗi ở nhánh ít gọi có thể lọt lưới. | **`Bits<const W: usize>` + `const assert`**: sai chiều rộng `Bits<4>` vs `Bits<8>` hoặc `Bits<0>` bị chặn đứng bằng **`E0308`/`E0080`** ngay lúc biên dịch. |
| **An toàn Miền Xung nhịp (`CDC`)** | Không có hệ thống kiểu theo miền xung nhịp ở mức ngôn ngữ C++ chuẩn; phụ thuộc hoàn toàn vào công cụ quét tĩnh ngoài (SpyGlass). | Khai báo `ClockDomain` bằng chuỗi hoặc đối tượng động; nối chéo miền chỉ phát hiện khi trình sinh netlist duyệt toàn đồ thị lúc chạy. | **`DomainSignal<D, T>` + `Sealed Trait ClockDomain`**: trộn `ClkFast` và `ClkSlow` bị từ chối ở cấp kiểu (`0` byte chi phí), buộc đi qua `TwoFlopSynchronizer`. |
| **An toàn Bộ nhớ của Bộ mô phỏng** | Con trỏ thô và quản lý thủ công trong testbench C++/SystemC dễ dính *use-after-free* hoặc rò rỉ bộ nhớ khi mô phỏng hàng triệu chu kỳ. | An toàn bộ nhớ nhờ bộ dọn rác (`GC`), nhưng tốc độ mô phỏng chậm hơn hàng chục lần và khó kiểm chứng vét cạn lớn. | **Sở hữu + `#![forbid(unsafe_code)]`**: tốc độ máy gốc gần ngang C++ nhưng tuyệt đối không lỗi bộ nhớ hay *data race*. |
| **Xác thực Lỗi & Ngữ nghĩa Mô phỏng** | Hỗ trợ kiểu 4 trạng thái qua thư viện (`sc_logic`), nhưng nhiều tác vụ HLS C++ mặc định 2 trạng thái gây lệch hành vi khi reset thiếu. | Dễ tạo biểu thức sinh mã Verilog không mong muốn do khác biệt ngữ nghĩa giữa điều khiển luồng động và mạch tĩnh. | **Tường minh `Signal::{Low, High, X, Z}` + `Result<_, HardwareError>`**: tách bạch không-hoảng-loạn, bắt buộc kiểm tra reset và DAG không chu trình. |
| **Phân mảnh Công cụ & Kiến trúc Phần cứng** | Hệ sinh thái Verilator/SystemC rất trưởng thành trong công nghiệp bán dẫn lâu đời, tích hợp sẵn mọi chuẩn EDA thương mại. | Dễ học và nhanh dựng nguyên mẫu thí nghiệm, nhưng thiếu lớp kiểm tra hợp đồng kiểu tĩnh trước pha dựng mạch. | Kết hợp sức mạnh kiểm thử đơn vị tích hợp (`cargo test`), hệ kiểu mạnh của Rust 2024 và khả năng sinh Verilog chuẩn ghép nối thẳng vào Yosys/Verilator. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Cập nhật thanh ghi liên tầng theo thứ tự xuôi thay vì mô phỏng đồng thời**:
   - ❌ **Đối mẫu**: Viết vòng lặp `for i in 1..N { flops[i] = flops[i - 1]; }` khi mô phỏng thanh ghi dịch hoặc đường ống nhiều tầng — làm giá trị tầng `0` lan truyền tức thì qua toàn bộ chuỗi thanh ghi trong cùng một chu kỳ.
   - ✅ **Chuẩn mực**: Duyệt ngược từ cuối về đầu `for i in (1..N).rev()` hoặc đọc toàn bộ trạng thái hiện tại thành bản chụp bất biến trước khi ghi trạng thái kế tiếp (`two-phase commit`), mô phỏng chính xác phép gán không chặn (`<=`) của silicon.
2. **Dùng kiểu `u64` trơn hoặc `bool` thay cho bus định chiều rộng `Bits<W>` và `Signal` 4 trạng thái**:
   - ❌ **Đối mẫu**: Truyền mọi giá trị bus bằng `u8`/`u64` thô rồi dùng phép `& 0x0F` rải rác khắp nơi, và dùng `bool` cho thanh ghi chưa reset khiến `0` và `X` bị trộn làm một.
   - ✅ **Chuẩn mực**: Dùng `Bits<const W: usize>` để trình biên dịch khóa chặt ranh giới độ rộng từng dây, gọi `checked_new` hoặc `.slice::<OFFSET, OUT>()` tường minh, và dùng `Signal::{Low, High, X, Z}` kèm `FlipFlopD::try_bool()` để phát hiện thanh ghi chưa reset.
3. **Nối thẳng tín hiệu giữa hai miền xung nhịp không đồng bộ**:
   - ❌ **Đối mẫu**: Cho phép hàm tổ hợp nhận trực tiếp hai `Signal` từ bộ thu mạng `250 MHz` và logic điều khiển `50 MHz`, đẩy rủi ro siêu ổn định vào giai đoạn kiểm thử thực địa.
   - ✅ **Chuẩn mực**: Bọc tín hiệu bằng `DomainSignal<ClkFast, T>` / `DomainSignal<ClkSlow, T>` (chi phí `0` byte qua `PhantomData`), khóa hàm ghép `combine_in_domain<D>` trong cùng một miền, và ép mọi giao tiếp chéo miền phải đi qua `TwoFlopSynchronizer<Src, Dst>`.
4. **Đẩy dữ liệu đường ống bất chấp trạng thái sẵn sàng của đầu ra**:
   - ❌ **Đối mẫu**: Dùng vòng lặp dịch thanh ghi cứng luôn dịch về phía trước mỗi chu kỳ mà bỏ qua tín hiệu đình trệ `out_ready = false` từ bộ nhớ hoặc bus phía sau, dẫn tới mất gói tin âm thầm.
   - ✅ **Chuẩn mực**: Cài đặt bắt tay `Valid`/`Ready` với áp lực ngược lan truyền ngược từ tầng cuối (`HandshakePipeline::tick`), chỉ nhận beat mới khi `in_ready == true` và giữ nguyên beat đang kẹt ở tầng cuối cho tới khi đầu ra sẵn sàng.
5. **Sinh mã Verilog từ danh sách nút thô chưa kiểm chứng bất biến đồ thị**:
   - ❌ **Đối mẫu**: Xuất thẳng chuỗi `assign` từ mảng nút thô có thể chứa tham chiếu vượt biên hoặc vòng lặp tổ hợp (`n1 -> n2 -> n1`), để dành lỗi cho trình tổng hợp sau 40 phút mới báo thất bại.
   - ✅ **Chuẩn mực**: Luôn đi qua cổng `Circuit::topological_order()` (thuật toán Kahn) để xác thực tính DAG không chu trình và kiểm tra hợp lệ cổng ra trước khi thực thi mô phỏng, phân tích STA và sinh Verilog RTL.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây cô lập từng tầng kỹ thuật của thiết kế phần cứng số thành các chương trình Rust 2024 thuần `std` ngắn gọn, biên dịch và chạy ngay để quan sát trực tiếp cơ chế hoạt động.

### Thí nghiệm 1: Logic 4 Trạng thái (`0`/`1`/`X`/`Z`), Xung đột Bus & Bảng tra cứu FPGA `LUT-4`

Thí nghiệm này kiểm chứng cách giá trị điều khiển ngăn chặn lan truyền `X` trong cổng `AND`/`OR`, cách `resolve_bus` phát hiện hai nguồn lái trái dấu trên cùng một dây, và cách `Lut4` dùng khai triển Shannon bỏ qua chân thứ 4 đang mang `X` khi hàm chỉ phụ thuộc `3` chân đầu.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sig { Low, High, X, Z }

impl Sig {
    fn to_bool(self) -> Option<bool> {
        match self {
            Sig::High => Some(true),
            Sig::Low => Some(false),
            _ => None,
        }
    }
    fn from_bool(b: bool) -> Self {
        if b { Sig::High } else { Sig::Low }
    }
}

fn and_4(a: Sig, b: Sig) -> Sig {
    match (a, b) {
        (Sig::Low, _) | (_, Sig::Low) => Sig::Low, // 0 là giá trị điều khiển
        (Sig::High, Sig::High) => Sig::High,
        _ => Sig::X,
    }
}

fn resolve_wire(drivers: &[Sig]) -> Sig {
    let mut acc: Option<Sig> = None;
    for &d in drivers {
        match d {
            Sig::Z => continue,
            Sig::X => return Sig::X,
            _ => match acc {
                None => acc = Some(d),
                Some(prev) if prev == d => {}
                Some(_) => return Sig::X, // Hai nguồn trái dấu -> ngắn mạch bus!
            },
        }
    }
    acc.unwrap_or(Sig::Z)
}

struct MiniLut4(u16);
impl MiniLut4 {
    fn from_fn(f: impl Fn(bool, bool, bool, bool) -> bool) -> Self {
        let mut init = 0u16;
        for idx in 0..16u16 {
            if f((idx & 1) != 0, (idx & 2) != 0, (idx & 4) != 0, (idx & 8) != 0) {
                init |= 1 << idx;
            }
        }
        Self(init)
    }
    fn eval(&self, inputs: [Sig; 4]) -> Sig {
        let (mut mask, mut vals) = (0usize, 0usize);
        for (i, s) in inputs.iter().enumerate() {
            if let Some(b) = s.to_bool() {
                mask |= 1 << i;
                if b { vals |= 1 << i; }
            }
        }
        let (mut has0, mut has1) = (false, false);
        for idx in 0..16usize {
            if (idx & mask) != vals { continue; }
            if ((self.0 >> idx) & 1) == 1 { has1 = true; } else { has0 = true; }
            if has0 && has1 { return Sig::X; }
        }
        Sig::from_bool(has1)
    }
}

fn main() {
    assert_eq!(and_4(Sig::Low, Sig::X), Sig::Low);
    assert_eq!(resolve_wire(&[Sig::Z, Sig::High]), Sig::High);
    assert_eq!(resolve_wire(&[Sig::High, Sig::Low]), Sig::X);

    // LUT-4 cài hàm XOR 3 biến (a ^ b ^ c): chân d có thể để X mà vẫn tính chuẩn!
    let lut = MiniLut4::from_fn(|a, b, c, _| a ^ b ^ c);
    assert_eq!(lut.eval([Sig::High, Sig::Low, Sig::High, Sig::X]), Sig::Low);
    assert_eq!(lut.eval([Sig::High, Sig::Low, Sig::X, Sig::Low]), Sig::X);
    println!("Thí nghiệm 1 OK: 4-state logic, xung đột bus và LUT-4 chuẩn silicon!");
}
```

### Thí nghiệm 2: Bus Định Chiều Rộng Tĩnh `Bits<W>` & Cây Tiền Tố Song Song Kogge–Stone

Thí nghiệm này chứng minh cách `Bits<const W: usize>` khóa chiều rộng dây trong hệ thống kiểu Rust (`resize`, `slice`, `checked_new`), sau đó đối chiếu toàn diện bộ cộng nối tiếp `Ripple-Carry` với cây tiền tố song song `Kogge–Stone` 8 bit trên tất cả `65.536` tổ hợp đầu vào.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Bus<const W: usize>(u64);

impl<const W: usize> Bus<W> {
    const OK: () = assert!(W >= 1 && W <= 64);
    const fn mask() -> u64 {
        let () = Self::OK;
        if W == 64 { u64::MAX } else { (1u64 << W) - 1 }
    }
    const fn checked(v: u64) -> Option<Self> {
        if v > Self::mask() { None } else { Some(Self(v)) }
    }
    const fn resize<const M: usize>(self) -> Bus<M> {
        Bus(self.0 & Bus::<M>::mask())
    }
    const fn add_carry(self, rhs: Self) -> (Self, bool) {
        let sum = self.0 + rhs.0;
        (Self(sum & Self::mask()), (sum >> W) != 0)
    }
}

fn kogge_stone_8(a: u8, b: u8) -> (u8, bool) {
    let (mut g, mut p) = ([false; 8], [false; 8]);
    for i in 0..8 {
        g[i] = ((a >> i) & 1) == 1 && ((b >> i) & 1) == 1;
        p[i] = ((a >> i) & 1) != ((b >> i) & 1);
    }
    let p0 = p;
    for stride in [1usize, 2, 4] {
        let (g_prev, p_prev) = (g, p);
        for i in stride..8 {
            g[i] = g_prev[i] || (p_prev[i] && g_prev[i - stride]);
            p[i] = p_prev[i] && p_prev[i - stride];
        }
    }
    let mut sum = 0u8;
    for i in 0..8 {
        let cin = if i == 0 { false } else { g[i - 1] };
        if p0[i] ^ cin { sum |= 1 << i; }
    }
    (sum, g[7])
}

fn main() {
    let x = Bus::<4>::checked(13).unwrap();
    let y = Bus::<4>::checked(6).unwrap();
    let (s4, c4) = x.add_carry(y);
    assert_eq!((s4.0, c4), (3, true));
    assert_eq!(Bus::<4>::checked(16), None);
    let _wide: Bus<12> = x.resize();

    for a in 0u16..256 {
        for b in 0u16..256 {
            let (ks, k_ov) = kogge_stone_8(a as u8, b as u8);
            assert_eq!(ks as u16, (a + b) & 0xFF);
            assert_eq!(k_ov, a + b > 255);
        }
    }
    println!("Thí nghiệm 2 OK: Bits<W> an toàn chiều rộng & Kogge–Stone khớp 65.536 cặp!");
}
```

### Thí nghiệm 3: Ngữ Nghĩa Cập Nhật Đồng Thời Trong Thanh Ghi Dịch & Máy Trạng Thái An Toàn

Thí nghiệm này đặt bản mô phỏng sai (vòng lặp xuôi làm sụp thanh ghi `4` tầng thành `1` chu kỳ trễ) cạnh bản đúng (vòng lặp ngược mô phỏng NBA `<=` mất đúng `4` chu kỳ), đồng thời xác minh máy trạng thái đèn giao thông không bao giờ vi phạm cạnh cấm.

```rust
fn shift_buggy_forward(regs: &mut [u8; 4], input: u8) -> u8 {
    // ❌ LỖI: mỗi tầng đọc giá trị MỚI vừa bị ghi đè của tầng trước!
    for i in 1..4 {
        regs[i] = regs[i - 1];
    }
    regs[0] = input;
    regs[3]
}

fn shift_correct_reverse(regs: &mut [u8; 4], input: u8) -> u8 {
    // ✅ ĐÚNG: đọc từ cuối về đầu như cập nhật đồng thời tại sườn lên clock
    for i in (1..4).rev() {
        regs[i] = regs[i - 1];
    }
    regs[0] = input;
    regs[3]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase { Red, Green, Amber }

fn main() {
    let mut bad = [0u8; 4];
    let mut good = [0u8; 4];
    let bad_seq = [1, 0, 0, 0].map(|v| shift_buggy_forward(&mut bad, v));
    let good_seq = [1, 0, 0, 0].map(|v| shift_correct_reverse(&mut good, v));

    assert_eq!(bad_seq, [0, 1, 0, 0], "bản sai làm bit 1 lọt ra ngay chu kỳ thứ 2 vì vòng lặp xuôi ghi đè liên hoàn!");
    assert_eq!(good_seq, [0, 0, 0, 1], "bản đúng xuất bit 1 tại đúng chu kỳ thứ 4!");

    let mut state = Phase::Red;
    for step in 0..9 {
        let next = match (state, step % 3) {
            (Phase::Red, 2) => Phase::Green,
            (Phase::Green, 2) => Phase::Amber,
            (Phase::Amber, 2) => Phase::Red,
            _ => state,
        };
        assert!(!(state == Phase::Green && next == Phase::Red), "cấm nhảy Green -> Red!");
        state = next;
    }
    println!("Thí nghiệm 3 OK: phát hiện lỗi chép xuôi và chứng minh FSM an toàn!");
}
```

### Thí nghiệm 4: Typestate Miền Xung Nhịp (`CDC`) & Đường Ống Bắt Tay Áp Lực Ngược `Valid`/`Ready`

Thí nghiệm này minh họa `DomainSignal<D, T>` với `PhantomData<D>` giữ kích thước `0` byte phụ trội khi đi qua `TwoFlopSynchronizer`, kết hợp với một đường ống 2 tầng có bắt tay áp lực ngược `Valid`/`Ready` bảo toàn thứ tự tuyệt đối khi đầu ra đình trệ.

```rust
use std::marker::PhantomData;

struct ClkA;
struct ClkB;

#[derive(Clone, Copy)]
struct Wire<D>(bool, PhantomData<D>);

struct Sync2FF<Src, Dst> {
    f1: bool,
    f2: bool,
    _d: PhantomData<(Src, Dst)>,
}

impl<Src, Dst> Sync2FF<Src, Dst> {
    fn new() -> Self { Self { f1: false, f2: false, _d: PhantomData } }
    fn tick(&mut self, inp: Wire<Src>) -> Wire<Dst> {
        self.f2 = self.f1;
        self.f1 = inp.0;
        Wire(self.f2, PhantomData)
    }
}

fn main() {
    assert_eq!(std::mem::size_of::<Wire<ClkA>>(), std::mem::size_of::<bool>());

    let mut cdc = Sync2FF::<ClkA, ClkB>::new();
    let pulse = Wire::<ClkA>(true, PhantomData);
    assert!(!cdc.tick(pulse).0);                    // Chu kỳ 1: mới vào f1, f2 vẫn false
    assert!(cdc.tick(Wire(false, PhantomData)).0);  // Chu kỳ 2: s1 đi sang f2, đồng bộ hoàn tất!
    assert!(!cdc.tick(Wire(false, PhantomData)).0); // Chu kỳ 3: f2 trở lại false

    // Đường ống 2 tầng đơn giản với áp lực ngược out_ready
    let mut s0: Option<u32> = None;
    let mut s1: Option<u32> = None;
    let mut out = Vec::new();
    let inputs = [10u32, 20, 30, 40];
    let mut idx = 0usize;
    for &out_ready in &[true, false, false, true, true, true, true, true] {
        let move1 = out_ready || s1.is_none();
        let move0 = s0.is_none() || move1;
        if out_ready && let Some(v) = s1.take() {
            out.push(v);
        }
        if move1 && s1.is_none() {
            s1 = s0.take();
        }
        if move0 && idx < inputs.len() {
            s0 = Some(inputs[idx]);
            idx += 1;
        }
    }
    assert_eq!(out, inputs);
    println!("Thí nghiệm 4 OK: CDC 2-FF & bắt tay áp lực ngược không mất gói!");
}
```

### Thí nghiệm 5: Netlist Đồ Thị Không Chu Trình (Kahn), Phân Tích STA & Sinh Mã Verilog RTL

Thí nghiệm cuối cùng xây dựng một mạch cổng chọn kênh `Mux` kết hợp `Xor`, xác thực không tồn tại vòng lặp bằng thuật toán Kahn, tính tần số $f_{\max}$ theo mô hình độ trễ `ps`, và sinh mã nguồn Verilog-2001 hoàn chỉnh.

```rust
use std::collections::VecDeque;

enum Gate { In(&'static str), Xor(usize, usize), Not(usize) }

fn topo_and_sta(nodes: &[Gate]) -> Result<(Vec<usize>, u32), &'static str> {
    let n = nodes.len();
    let mut indeg = vec![0usize; n];
    let mut adj = vec![Vec::new(); n];
    for (i, g) in nodes.iter().enumerate() {
        let deps: Vec<usize> = match *g {
            Gate::In(_) => vec![],
            Gate::Not(a) => vec![a],
            Gate::Xor(a, b) => vec![a, b],
        };
        for d in deps {
            if d >= n { return Err("chỉ số vượt biên"); }
            indeg[i] += 1;
            adj[d].push(i);
        }
    }
    let mut q: VecDeque<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut order = Vec::with_capacity(n);
    while let Some(u) = q.pop_front() {
        order.push(u);
        for &v in &adj[u] {
            indeg[v] -= 1;
            if indeg[v] == 0 { q.push_back(v); }
        }
    }
    if order.len() != n { return Err("vòng lặp tổ hợp!"); }

    let mut ps = vec![0u32; n];
    for &i in &order {
        ps[i] = match nodes[i] {
            Gate::In(_) => 0,
            Gate::Not(a) => ps[a] + 100,
            Gate::Xor(a, b) => ps[a].max(ps[b]) + 240,
        };
    }
    Ok((order, ps.into_iter().max().unwrap_or(0)))
}

fn main() {
    let nodes = [Gate::In("a"), Gate::In("b"), Gate::Xor(0, 1), Gate::Not(2)];
    let (order, comb_ps) = topo_and_sta(&nodes).unwrap();
    let fmax_mhz = 1_000_000.0 / (comb_ps + 420) as f64;
    println!("Thứ tự Kahn: {order:?} | comb={comb_ps} ps | f_max={fmax_mhz:.1} MHz");

    for i in order {
        match nodes[i] {
            Gate::In(name) => println!("  assign n{i} = {name};"),
            Gate::Xor(a, b) => println!("  assign n{i} = n{a} ^ n{b};"),
            Gate::Not(a) => println!("  assign n{i} = ~n{a};"),
        }
    }
    let cyclic = [Gate::Not(1), Gate::Not(0)];
    assert_eq!(topo_and_sta(&cyclic), Err("vòng lặp tổ hợp!"));
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch67/src/main.rs`)**: Triển khai đầy đủ tám mô-đun (`error`, `logic`, `bits`, `arithmetic`, `sequential`, `cdc`, `pipeline`, `netlist`) với `#![forbid(unsafe_code)]`, không cảnh báo mã chết, `0` phụ thuộc ngoài và **`28` bài kiểm thử đơn vị tất định** (bao gồm kiểm chứng vét cạn cả `65.536` tổ hợp hai kiến trúc bộ cộng). Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch67` và `cargo test -p ch67` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch67` & Bất biến Kỹ thuật

Crate `code/ch67/src/main.rs` tái xuất giao diện sạch ra gốc crate và chia trách nhiệm giữa tám mô-đun liên kết chặt chẽ với nhau qua hợp đồng kiểu tĩnh và kết quả lỗi tường minh:

1. **Mô-đun `error` (`HardwareError`)**: Định nghĩa `8` biến thể lỗi có cấu trúc cài đặt `Copy` và `std::error::Error` — tràn độ rộng `Bits<W>` (`BitWidthOverflow`), cắt lát bit sai (`InvalidBitSlice`), số tầng đường ống bằng 0 (`InvalidPipelineStages`), đọc thanh ghi chưa reset (`UninitializedRegister`), tham chiếu netlist ngoài biên (`InvalidNodeRef`), vòng lặp tổ hợp (`CombinationalLoop`), thiếu cổng ra (`EmptyNetlistOutputs`), và tên module Verilog sai chuẩn (`InvalidModuleName`).
2. **Mô-đun `logic` (`Signal`, `not_gate`..`nor_gate`, `mux2`, `tri_buf`, `resolve_bus`, `Lut4`, `Lut6`)**: Cài đặt trọn vẹn logic 4 trạng thái chuẩn IEEE 1364 (`Low`, `High`, `X`, `Z`) kèm quy tắc giá trị điều khiển, hợp nhất nhiều nguồn lái trên bus 3 trạng thái để phát hiện xung đột, và hai mô hình bảng tra cứu FPGA `Lut4` (`u16`) / `Lut6` (`u64`) dùng thuật toán `eval_lut_table` quét khai triển Shannon chính xác cho mọi tổ hợp đầu vào chứa `X`/`Z`.
3. **Mô-đun `bits` (`Bits<const W: usize>`)**: Thực thi bus không dấu độ rộng `1..=64` bit kiểm tra tĩnh ngay khi đơn hình hóa qua `const VALID_WIDTH`. Các hàm `checked_new`, `wrapping_new`, `add_with_carry`, `resize`, `slice`, `bit`, `parity` và phép toán bit giữ nguyên bất biến mặt nạ `raw <= mask()` trên mọi đường thực thi.
4. **Mô-đun `arithmetic` (`half_adder`, `full_adder`, `AdderResult`, `ripple_adder_8bit`, `lookahead_adder_8bit`)**: Đặt cạnh nhau bộ cộng nối tiếp (`24` tầng cổng, `40` cổng) và cây tiền tố song song **Kogge–Stone** (`8` tầng cổng, `68` cổng) thực thi thật ba tầng `stride = 1, 2, 4` trên mảng `(G, P)`, cho phép chứng minh định lượng đường cong diện tích–tốc độ trên cùng `65.536` tổ hợp.
5. **Mô-đun `sequential` (`FlipFlopD`, `ShiftRegister<const N: usize>`, `TrafficLight`, `TrafficController`)**: Mô phỏng chốt trạng thái sườn lên kèm xung `enable` (`rising_edge_en`), ép khởi tạo `Signal::X` trước khi `reset()` (kèm `try_bool` trả `UninitializedRegister`), duy trì cập nhật ngược `(1..N).rev()` cho thanh ghi dịch `N >= 1`, và thực thi FSM Moore đèn giao thông có kiểm chứng bất biến `is_legal_transition`.
6. **Mô-đun `cdc` (`ClockDomain`, `ClkFast`, `ClkSlow`, `DomainSignal<D, T>`, `combine_in_domain`, `TwoFlopSynchronizer`)**: Dùng *sealed trait* `ClockDomain` và `PhantomData` (`0` byte chi phí bộ nhớ) để ngăn tuyệt đối việc trộn dây giữa `ClkFast` và `ClkSlow` ở thời gian biên dịch, đồng thời mô hình hóa độ trễ `2` chu kỳ đích của bộ đồng bộ `2-FF`.
7. **Mô-đun `pipeline` (`PipelineResult`, `try_run_unpipelined`, `try_run_pipelined`, `HandshakePipeline`, `HandshakeStep`)**: Tách rõ độ trễ với thông lượng ở đường ống lý tưởng và bổ sung `HandshakePipeline` hỗ trợ áp lực ngược `Valid`/`Ready` đàn hồi (dồn khít các ô trống khi đầu cuối kéo `out_ready = false` mà không làm mất hoặc lặp một phần tử nào).
8. **Mô-đun `netlist` (`Node`, `GateDelays`, `TimingReport`, `Circuit`)**: Lưu đồ thị mức cổng kèm danh sách cổng ra đặt tên, chạy thuật toán sắp xếp tô-pô **Kahn** để bắt vòng lặp tổ hợp trước mọi thao tác mô phỏng (`try_simulate`), ước lượng tần số tối đa (`timing_report`), và xuất mã nguồn **Verilog-2001** chuẩn mực (`to_verilog`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi mô hình hóa phần cứng số bằng kiểu mạnh của Rust 2024, phần lớn lỗi mà bạn từng phải chờ `40` phút tổng hợp mới phát hiện ra trong Verilog nay hiện ngay dưới dạng lỗi biên dịch của `rustc` — mỗi mã lỗi tương ứng với một quy tắc vật lý của mạch điện:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân trong thiết kế phần cứng | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0308** | ``expected `DomainSignal<ClkSlow>`, found `DomainSignal<ClkFast>` `` (hoặc ``expected `Bits<4>`, found `Bits<8>` ``) | Nối thẳng tín hiệu giữa hai miền xung nhịp không đồng bộ (`ClkFast` sang `ClkSlow`), hoặc gán nhầm dây `8` bit vào cổng `4` bit mà không cắt/mở rộng tường minh. | Cho tín hiệu chéo miền đi qua `TwoFlopSynchronizer<ClkFast, ClkSlow>`, hoặc dùng `.resize::<M>()` / `.slice::<OFFSET, OUT>()` trên `Bits<W>`. |
| **E0277** | ``the trait bound `ClkExternal: ClockDomain` is not satisfied`` (hoặc `` `Signal: Copy` is not satisfied``) | Tự tạo kiểu miền xung nhịp ngoài hoặc đặt thanh ghi không cài `Copy` vào cú pháp khởi tạo mảng lặp `[FlipFlopD::new(); N]`. | Chỉ dùng các miền xung nhịp hợp lệ cài `ClockDomain`; thêm `#[derive(Clone, Copy)]` cho các kiểu tín hiệu nguyên thủy và `FlipFlopD`. |
| **E0382** | `use of moved value: sig` | Quên `Copy` cho `Signal`: trong phần cứng, một dây dẫn vật lý có thể rẽ nhánh đi tới nhiều cổng cùng lúc (`nand_gate(sig, sig)`), nên giá trị tín hiệu phải sao chép được. | Triển khai `Copy` cho kiểu enum tín hiệu thuần giá trị hoặc truyền tham chiếu khi làm việc với kiểu thanh ghi lớn không `Copy`. |
| **E0596** | `cannot borrow cnt as mutable, as it is not declared as mutable` | Gọi hàm mô phỏng sườn xung nhịp `rising_edge(&mut self)` lên một biến thanh ghi hoặc bộ điều khiển FSM khai báo bất biến. | Khai báo `let mut sr = ShiftRegister::<4>::new();` cho các khối có trạng thái thay đổi theo xung nhịp. |
| **E0080** | `evaluation panicked: Bits<W> yêu cầu 1 <= W <= 64` | Cố khởi tạo bus có độ rộng phi vật lý `0` bit (`Bits::<0>`) hoặc lớn hơn `64` bit. | Đặt hằng tham số `W` trong dải `1..=64` (hoặc thiết kế kiểu bus ghép nhiều từ `64` bit nếu cần độ rộng siêu lớn). |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch hai đoạn mã minh họa các lỗi thiết kế phần cứng kinh điển bằng `rustc --edition 2024`, trình biên dịch bắt lỗi kiểm tra kiểu và trait (`E0308`, `E0277`) trước khi chuyển sang kiểm tra mượn và đánh giá hằng (`E0382`, `E0596`, `E0080`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::marker::PhantomData;

#[derive(Debug, Clone, Copy)]
enum Signal { Low, High }

mod sealed { pub trait Domain {} }
trait ClockDomain: sealed::Domain {}
struct ClkFast;
struct ClkSlow;
struct ClkExternal;
impl sealed::Domain for ClkFast {}
impl ClockDomain for ClkFast {}
impl sealed::Domain for ClkSlow {}
impl ClockDomain for ClkSlow {}

struct DomainSignal<D: ClockDomain>(Signal, PhantomData<D>);
struct Bits<const W: usize>(u64);

fn combine_slow(a: DomainSignal<ClkSlow>, b: DomainSignal<ClkSlow>) -> DomainSignal<ClkSlow> {
    let _ = (a, b);
    DomainSignal(Signal::Low, PhantomData)
}

fn main() {
    let fast = DomainSignal::<ClkFast>(Signal::High, PhantomData);
    let slow = DomainSignal::<ClkSlow>(Signal::Low, PhantomData);
    let _ = combine_slow(fast, slow);

    let w8 = Bits::<8>(42);
    let _w4: Bits<4> = w8;

    let _bad = DomainSignal::<ClkExternal>(Signal::Low, PhantomData);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024` cho nhóm lỗi kiểm tra kiểu và niêm phong miền xung nhịp (`E0308`, `E0277`):

```text
error[E0308]: mismatched types
  --> <anon>:27:26
   |
27 |     let _ = combine_slow(fast, slow);
   |             ------------ ^^^^ expected `DomainSignal<ClkSlow>`, found `DomainSignal<ClkFast>`
   |             |
   |             arguments to this function are incorrect
   |
   = note: expected struct `DomainSignal<ClkSlow>`
              found struct `DomainSignal<ClkFast>`

error[E0308]: mismatched types
  --> <anon>:30:24
   |
30 |     let _w4: Bits<4> = w8;
   |              -------   ^^ expected `4`, found `8`
   |              |
   |              expected due to this
   |
   = note: expected struct `Bits<4>`
              found struct `Bits<8>`

error[E0277]: the trait bound `ClkExternal: ClockDomain` is not satisfied
  --> <anon>:32:16
   |
32 |     let _bad = DomainSignal::<ClkExternal>(Signal::Low, PhantomData);
   |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ unsatisfied trait bound
```

Tương tự, với các lỗi rẽ nhánh dây tín hiệu thiếu `Copy` (`E0382`), quên `mut` trên mạch tuần tự (`E0596`) và khởi tạo độ rộng `0` bit (`E0080`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (nhóm lỗi Borrow Checker & Const Eval):
#[derive(Debug)]
enum NonCopySignal { Low, High }

fn nand_non_copy(a: NonCopySignal, b: NonCopySignal) -> NonCopySignal {
    let _ = (a, b);
    NonCopySignal::Low
}

struct Counter { v: u8 }
impl Counter {
    fn tick(&mut self) { self.v = self.v.wrapping_add(1); }
}

struct BitsChecked<const W: usize>(u64);
impl<const W: usize> BitsChecked<W> {
    const OK: () = assert!(W >= 1 && W <= 64, "Bits<W> yêu cầu 1 <= W <= 64");
    const fn new(v: u64) -> Self {
        let () = Self::OK;
        Self(v)
    }
}

fn main() {
    let sig = NonCopySignal::High;
    let _ = nand_non_copy(sig, sig);

    let cnt = Counter { v: 0 };
    cnt.tick();

    let _zero = BitsChecked::<0>::new(0);
}
```

Đầu ra chẩn đoán tương ứng thu được từ `rustc --edition 2024`:

```text
error[E0382]: use of moved value: `sig`
  --> <anon>:16:32
   |
15 |     let sig = NonCopySignal::High;
   |         --- move occurs because `sig` has type `NonCopySignal`, which does not implement the `Copy` trait
16 |     let _ = nand_non_copy(sig, sig);
   |                           ---  ^^^ value used here after move

error[E0596]: cannot borrow `cnt` as mutable, as it is not declared as mutable
  --> <anon>:19:5
   |
19 |     cnt.tick();
   |     ^^^ cannot borrow as mutable

error[E0080]: evaluation panicked: Bits<W> yêu cầu 1 <= W <= 64
 --> <anon>:3:20
  |
3 | ...() = assert!(W >= 1 && W <= 64, "Bits<W> yêu cầu 1 <= W <= 64");
  |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ evaluation of `BitsChecked::<0>::OK` failed here
note: the above error was encountered while instantiating `fn BitsChecked::<0>::new`
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Phần mềm song song theo thời gian; phần cứng song song theo không gian**: Vòng lặp `for i in 0..8` trong thiết kế mạch trải phẳng thành `8` bản sao phần cứng chạy cùng lúc, còn rẽ nhánh `if` tổng hợp thành bộ chọn kênh `mux2` nơi cả hai nhánh đều tồn tại và cùng tiêu thụ diện tích silicon.
2. **Logic 4 trạng thái (`0`/`1`/`X`/`Z`) và LUT FPGA phản ánh vật lý mạch thật**: Giá trị điều khiển (`0` với `AND`, `1` với `OR`) có thể triệt tiêu trạng thái `X`, trong khi `XOR` luôn lan truyền `X`; mọi bảng chân trị 4 hoặc 6 biến đều nạp trực tiếp vào `LUT-4`/`LUT-6` và hai nguồn lái trái dấu trên cùng dây bus sẽ tạo xung đột `X`.
3. **Hệ thống kiểu mạnh của Rust khóa chặt chiều rộng bus và miền xung nhịp trước khi tổng hợp**: Kiểu `Bits<const W: usize>` chặn gán nhầm độ rộng dây và cấu hình `W = 0` ngay lúc biên dịch, còn `DomainSignal<D, T>` ngăn chặn rò rỉ tín hiệu chéo miền xung nhịp trừ khi đi qua bộ đồng bộ `TwoFlopSynchronizer`.
4. **Độ trễ và thông lượng là hai đại lượng tách biệt, còn cập nhật tuần tự phải đồng thời**: Đường ống giữ nguyên độ trễ từng phần tử nhưng nâng thông lượng tiến tới `1` kết quả/chu kỳ khi đầy ống, cần bắt tay `Valid`/`Ready` để chống mất gói khi đình trệ, và mọi mô phỏng thanh ghi nhiều tầng phải chép từ cuối về đầu hoặc theo hai pha đọc-trước-ghi-sau.
5. **Đồ thị DAG, đánh đổi diện tích–tốc độ và phân tích STA đứng trước bước sinh Verilog**: Bộ cộng nối tiếp nhỏ gọn (`40` cổng, sâu `24`) đối lập với cây tiền tố Kogge–Stone (`68` cổng, sâu `8`); chỉ sau khi thuật toán Kahn chứng minh netlist không vòng lặp và tính toán $f_{\max}$ hợp lệ thì thiết kế mới được xuất sang mã Verilog RTL.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đếm nhị phân đồng bộ 4 bit `Counter4` kiểm soát trạng thái `X` với `FlipFlopD`)**:
   Sử dụng `FlipFlopD`, `Signal` và `HardwareError` của crate `ch67`:
   - Viết `pub struct Counter4 { flops: [FlipFlopD; 4] }` kèm `pub fn reset(&mut self)` và `pub fn value(&self) -> Result<u8, HardwareError>` (gọi `FlipFlopD::try_bool` để trả về `Err(HardwareError::UninitializedRegister { .. })` nếu chưa reset!).
   - Cài đặt `pub fn rising_edge(&mut self) -> Result<u8, HardwareError>` theo mô hình hai bước: bước 1 đọc toàn bộ trạng thái hiện tại để tính mảng `toggle: [bool; 4]` (bit `i` đảo khi mọi bit thấp hơn đều bằng `1`), bước 2 cập nhật đồng thời cả `4` flip-flop.
   - Viết `#[test]` và `fn main()` chứng minh: gọi `rising_edge()` trước `reset()` báo lỗi `UninitializedRegister`, và sau `reset()` bộ đếm đếm chính xác `1..=15` rồi quay vòng về `0`.

2. **Bài tập 2 (Trung bình — Bộ nhân mảng tổ hợp `4×4` bit dùng `and_gate`, `half_adder` và `full_adder`)**:
   Sử dụng `Signal`, `and_gate`, `half_adder`, `full_adder`, `Bits` và `HardwareError` của crate `ch67`:
   - Viết `pub fn array_multiply_4x4(a: Bits<4>, b: Bits<4>) -> Result<(Bits<8>, usize), HardwareError>` dựng mạng nhân mảng `4×4` bit thực sự từ `16` tích từng phần `and_gate(a.bit(j)?, b.bit(i)?)` và cộng dồn qua `3` bộ `half_adder` + `9` bộ `full_adder` (`12` bộ cộng tổng cộng).
   - Viết `#[test]` và `fn main()` kiểm thử vét cạn toàn bộ `256` cặp đầu vào `(0..16) × (0..16)` để chứng minh kết quả khớp tuyệt đối phép nhân `a * b` và số lượng bộ cộng luôn cố định bằng `12`.

3. **Bài tập 3 (Nâng cao — Bộ phát hiện sườn lên qua miền xung nhịp `EdgeDetectorCdc` dùng `TwoFlopSynchronizer`)**:
   Sử dụng `ClkFast`, `ClkSlow`, `DomainSignal`, `TwoFlopSynchronizer`, `FlipFlopD`, `Signal`, `and_gate` và `not_gate` của crate `ch67`:
   - Xây dựng `pub struct EdgeDetectorCdc` chứa một `TwoFlopSynchronizer<ClkFast, ClkSlow>` và một `prev: FlipFlopD` nằm ở miền `ClkSlow`.
   - Cài đặt `pub fn reset(&mut self)` và `pub fn tick_slow(&mut self, fast_sig: DomainSignal<ClkFast, Signal>) -> Result<DomainSignal<ClkSlow, Signal>, HardwareError>`: đồng bộ `fast_sig` qua `TwoFlopSynchronizer`, kiểm tra trạng thái hợp lệ bằng `try_bool` trước khi lấy `prev.q()`, chốt giá trị đồng bộ mới vào `prev`, và trả về xung phát hiện sườn lên `and_gate(synced, not_gate(old_prev))` (chỉ bật `High` đúng `1` chu kỳ khi tín hiệu vừa chuyển `Low -> High`).
   - Viết `#[test]` và `fn main()` chứng minh: quên `reset()` báo lỗi `UninitializedRegister`, khi kích `fast_sig` từ `Low` lên `High` và giữ nguyên `High` trong `4` chu kỳ `ClkSlow`, ngõ ra chỉ phát đúng **một xung `High` duy nhất** ở chu kỳ thứ 2 sau khi đồng bộ xong.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Để kiểm tra cả `4` thanh ghi trước khi cập nhật, hãy đọc `self.flops[i].try_bool("counter4")?` trong bước 1 để thu thập mảng `[bool; 4]` và tính tín hiệu `toggle[i] = all_lower_ones`. Chỉ sau khi bước 1 thành công hoàn toàn mới chạy bước 2 gọi `rising_edge(Signal::from_bool(old ^ toggle[i]))` lên từng `FlipFlopD`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Default)]
pub struct Counter4 {
    flops: [FlipFlopD; 4],
}

impl Counter4 {
    pub const fn new() -> Self {
        Self {
            flops: [FlipFlopD::new(); 4],
        }
    }

    pub fn reset(&mut self) {
        for flop in &mut self.flops {
            flop.reset();
        }
    }

    pub fn value(&self) -> Result<u8, HardwareError> {
        let mut acc = 0u8;
        for (i, flop) in self.flops.iter().enumerate() {
            if flop.try_bool("counter4")? {
                acc |= 1 << i;
            }
        }
        Ok(acc)
    }

    pub fn rising_edge(&mut self) -> Result<u8, HardwareError> {
        // Bước 1: đọc toàn bộ trạng thái cũ và tính logic tổ hợp `toggle`
        let mut old_bits = [false; 4];
        let mut toggle = [false; 4];
        let mut all_lower_ones = true;

        for (i, flop) in self.flops.iter().enumerate() {
            let bit = flop.try_bool("counter4")?;
            old_bits[i] = bit;
            toggle[i] = all_lower_ones;
            all_lower_ones &= bit;
        }

        // Bước 2: chốt đồng thời trạng thái mới vào 4 flip-flop
        for (i, flop) in self.flops.iter_mut().enumerate() {
            flop.rising_edge(Signal::from_bool(old_bits[i] ^ toggle[i]));
        }
        self.value()
    }
}

#[test]
fn exercise_1_counter4_enforces_reset_and_wraps_at_16() {
    let mut cnt = Counter4::new();
    assert_eq!(
        cnt.rising_edge(),
        Err(HardwareError::UninitializedRegister { context: "counter4" })
    );

    cnt.reset();
    assert_eq!(cnt.value(), Ok(0));
    for expected in 1..=15 {
        assert_eq!(cnt.rising_edge(), Ok(expected));
    }
    assert_eq!(cnt.rising_edge(), Ok(0));
}

fn main() -> Result<(), HardwareError> {
    let mut cnt = Counter4::new();
    cnt.reset();
    let seq: Vec<u8> = (0..17)
        .map(|_| cnt.rising_edge())
        .collect::<Result<_, _>>()?;
    assert_eq!(seq[14], 15);
    assert_eq!(seq[15], 0);
    println!("Bài tập 1 hoàn tất: chuỗi 17 nhịp đếm = {seq:?}");
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Tạo ma trận `pp[i][j] = and_gate(a.bit(j)?, b.bit(i)?)` cho `i, j in 0..4`. Ở hàng `i = 0`, giữ nguyên `acc = [pp[0][0], pp[0][1], pp[0][2], pp[0][3], Signal::Low]`, xuất bit kết quả `out[0] = pp[0][0]`. Với mỗi hàng `i in 1..=3`, cộng `4` bit hàng `i` vào phần dịch phải `acc[1..=4]` bằng một chuỗi `4` bộ cộng (`half_adder` cho bit đầu tiên của hàng, hoặc `full_adder` nối tiếp `carry`) để tạo ra `out[i]` và cập nhật `acc` cho hàng kế tiếp.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn array_multiply_4x4(
    a: Bits<4>,
    b: Bits<4>,
) -> Result<(Bits<8>, usize), HardwareError> {
    let mut pp = [[Signal::Low; 4]; 4];
    for (i, row) in pp.iter_mut().enumerate() {
        let bi = b.bit(i)?;
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = and_gate(a.bit(j)?, bi);
        }
    }

    let mut product_bits = [Signal::Low; 8];
    product_bits[0] = pp[0][0];

    // Bộ tích lũy 4 bit dọc theo từng hàng của mảng cộng Carry-Propagate
    let mut acc = [pp[0][1], pp[0][2], pp[0][3], Signal::Low];
    let mut adder_count = 0usize;

    for (row_idx, row) in pp.iter().enumerate().skip(1) {
        let mut carry = Signal::Low;
        let mut next_acc = [Signal::Low; 4];

        for col in 0..4 {
            let (s, c) = if col == 0 {
                half_adder(row[0], acc[0])
            } else {
                full_adder(row[col], acc[col], carry)
            };
            adder_count += 1;
            carry = c;

            if col == 0 {
                product_bits[row_idx] = s;
            } else {
                next_acc[col - 1] = s;
            }
        }
        next_acc[3] = carry;
        acc = next_acc;
    }

    product_bits[4..8].copy_from_slice(&acc);

    let mut raw = 0u64;
    for (idx, sig) in product_bits.into_iter().enumerate() {
        if sig == Signal::High {
            raw |= 1 << idx;
        }
    }
    Ok((Bits::<8>::checked_new(raw)?, adder_count))
}

#[test]
fn exercise_2_array_multiplier_matches_all_256_pairs() {
    for a in 0u64..16 {
        for b in 0u64..16 {
            let ba = Bits::<4>::checked_new(a).unwrap();
            let bb = Bits::<4>::checked_new(b).unwrap();
            let (prod, adders) = array_multiply_4x4(ba, bb).unwrap();
            assert_eq!(prod.value(), a * b, "{a} * {b}");
            assert_eq!(adders, 12);
        }
    }
}

fn main() -> Result<(), HardwareError> {
    let a = Bits::<4>::checked_new(13)?;
    let b = Bits::<4>::checked_new(11)?;
    let (prod, adders) = array_multiply_4x4(a, b)?;
    assert_eq!(prod.value(), 143);
    println!("Bài tập 2 hoàn tất: 13 × 11 = {} (sử dụng {adders} bộ cộng)", prod.value());
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Bên trong `tick_slow`, trước tiên kiểm tra `let old_prev_bool = self.prev.try_bool("edge_detector_prev")?;` để chặn trường hợp chưa `reset()`. Sau đó gọi `let synced = self.sync.tick_dst(fast_sig).into_inner();`, lấy `let edge = and_gate(synced, not_gate(Signal::from_bool(old_prev_bool)));`, rồi cuối cùng mới chốt `self.prev.rising_edge(synced);` và bọc `edge` vào `DomainSignal::<ClkSlow, Signal>::new(edge)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct EdgeDetectorCdc {
    sync: TwoFlopSynchronizer<ClkFast, ClkSlow>,
    prev: FlipFlopD,
}

impl Default for EdgeDetectorCdc {
    fn default() -> Self {
        Self::new()
    }
}

impl EdgeDetectorCdc {
    pub const fn new() -> Self {
        Self {
            sync: TwoFlopSynchronizer::new(),
            prev: FlipFlopD::new(),
        }
    }

    pub fn reset(&mut self) {
        self.sync.reset();
        self.prev.reset();
    }

    pub fn tick_slow(
        &mut self,
        fast_sig: DomainSignal<ClkFast, Signal>,
    ) -> Result<DomainSignal<ClkSlow, Signal>, HardwareError> {
        let old_prev = self.prev.try_bool("edge_detector_prev")?;
        let synced = self.sync.tick_dst(fast_sig).into_inner();
        let pulse = and_gate(synced, not_gate(Signal::from_bool(old_prev)));
        self.prev.rising_edge(synced);
        Ok(DomainSignal::new(pulse))
    }
}

#[test]
fn exercise_3_edge_detector_cdc_emits_single_cycle_pulse() {
    let mut det = EdgeDetectorCdc::new();
    let fast_high = DomainSignal::<ClkFast, Signal>::new(Signal::High);
    assert_eq!(
        det.tick_slow(fast_high),
        Err(HardwareError::UninitializedRegister {
            context: "edge_detector_prev"
        })
    );

    det.reset();
    // Chu kỳ 1: stage1 chốt High, stage2 xuất Low -> chưa có xung
    assert_eq!(det.tick_slow(fast_high).unwrap().into_inner(), Signal::Low);
    // Chu kỳ 2: stage2 xuất High lần đầu trong khi old_prev = Low -> phát xung High!
    assert_eq!(det.tick_slow(fast_high).unwrap().into_inner(), Signal::High);
    // Chu kỳ 3 & 4: fast_sig vẫn giữ High nhưng old_prev đã lên High -> ngõ ra về Low!
    assert_eq!(det.tick_slow(fast_high).unwrap().into_inner(), Signal::Low);
    assert_eq!(det.tick_slow(fast_high).unwrap().into_inner(), Signal::Low);
}

fn main() -> Result<(), HardwareError> {
    let mut det = EdgeDetectorCdc::new();
    det.reset();
    let fast_high = DomainSignal::<ClkFast, Signal>::new(Signal::High);
    let pulses: Vec<Signal> = (0..4)
        .map(|_| det.tick_slow(fast_high).map(|d| d.into_inner()))
        .collect::<Result<_, _>>()?;
    assert_eq!(pulses, vec![Signal::Low, Signal::High, Signal::Low, Signal::Low]);
    println!("Bài tập 3 hoàn tất: chuỗi phát hiện sườn lên qua CDC = {pulses:?}");
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. The Embedded Rust Working Group — *The Embedded Rust Book* (<https://docs.rust-embedded.org/book/>): `no_std`, MMIO & Typestate Peripheral Patterns.
2. David Money Harris & Sarah L. Harris — *Digital Design and Computer Architecture: RISC-V Edition* (Morgan Kaufmann, 2021): cổng logic, Flip-Flop, Pipeline & Critical Path.
3. Samit Basu — *RHDL: Hardware Design Language in Rust* & Jane Street — *Hardcaml Hardware Design Documentation*.
