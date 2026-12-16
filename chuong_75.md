# Chương 75: Dữ liệu thị trường — Giao thức nhị phân, Phát hiện khe & Sổ lệnh (Market Data Pipeline)

## Giới thiệu & Mục tiêu học tập

Trong ngân sách độ trễ **dây tới lệnh** (*wire-to-order*) đã bóc tách ở [Chương 74](./chuong_74.md), khoảng thời gian từ lúc gói tin chạm card mạng qua DMA cho tới khi chiến lược ra quyết định thường chỉ xoay quanh vài trăm nanosecond. Đứng ngay ở cửa ngõ đầu tiên của đường ống ấy là **tầng xử lý dữ liệu thị trường** (*market data pipeline*): giải mã luồng byte từ dây mạng, phát hiện gói tin bị thất lạc trên kênh multicast, sắp xếp lại đúng thứ tự nhân quả, dựng trạng thái sổ lệnh hiện hành và kiểm tra tính lành mạnh của dữ liệu trước khi một phép tính tín hiệu hay một lệnh giao dịch nào được phép rời khỏi máy chủ. Nếu tầng này giải mã sai một số nguyên 8 byte, bỏ sót một bản tin huỷ lệnh, hoặc để lọt một mức giá rỗng vào đỉnh sổ, thì mọi vòng Disruptor không khoá hay mọi tối ưu hoá bộ nhớ đệm ở phía sau đều chỉ đang tăng tốc quá trình tính toán trên dữ liệu rác.

Những hệ thống giao dịch thực tế không thiết kế tầng dữ liệu thị trường theo cách ngẫu hứng; từng lớp phòng vệ trong kiến trúc của nó đều được đúc kết từ những sự cố tốn kém hàng triệu USD ngoài thị trường và từ giới hạn vật lý của mạng lẫn vi xử lý:

1. **Bloat văn bản JSON/FIX đối đầu Giao thức Nhị phân Kiểu Nasdaq ITCH**: Một thông điệp thêm lệnh dưới dạng JSON chứa khoảng `100` đến `200` byte ký tự ASCII, buộc CPU phải quét dấu ngoặc nhọn, tìm dấu phẩy, khớp chuỗi khoá `"price"`, phân tích chuỗi thập phân dấu phẩy động và cấp phát chuỗi trên heap — tổng thời gian tiêu tốn khoảng `1–5 µs` và gây ô nhiễm nặng bộ nhớ đệm L1. Trái lại, giao thức nhị phân trường cố định như **Nasdaq TotalView-ITCH 5.0** hay **CME MDP 3.0** nhồi trọn vẹn một bản tin thêm lệnh vào `36–50` byte tại các độ lệch (*offset*) cứng đã định trước. Bộ phân tích chỉ cần kiểm tra độ dài lát cắt một lần rồi đọc thẳng số nguyên bằng lệnh `mov` kèm `bswap` trên CPU — hoàn thành trong vài chục nanosecond với **zero allocation**.
2. **Bão Yêu cầu Phát lại (*Retransmission Storm*) trên Mạng Multicast UDP**: Sở giao dịch phát dữ liệu thị trường cho hàng nghìn thành viên cùng lúc qua **UDP multicast** (thường đi theo cặp luồng dự phòng **Feed A** và **Feed B**, chẳng hạn giao thức **MoldUDP64** của Nasdaq). UDP loại bỏ được hiện tượng nghẽn đầu hàng (*head-of-line blocking*) của TCP nhưng đánh đổi bằng hai sự thật khắc nghiệt: gói tin có thể đến đảo thứ tự hoặc biến mất hẳn khi bộ đệm công tắc mạng (*switch buffer*) tràn lúc thị trường biến động mạnh. Nếu một bộ phát hiện khe ngây thơ gửi yêu cầu phát lại mỗi khi thấy `seq > expected_seq`, thì sau khi mất `2` gói `104..=105`, toàn bộ `50.000` thông điệp tiếp theo (`106, 107, ...`) đều bị coi là thiếu khe và tạo ra hàng chục nghìn yêu cầu phát lại trùng lặp — tự đánh sập chính máy chủ khôi phục của sàn đúng lúc thanh khoản hỗn loạn nhất.
3. **Sổ Chéo (*Crossed Book*) & Chọn lọc Bất lợi (*Adverse Selection*) trên Hàng đợi L3**: Khi một bản tin huỷ lệnh hoặc thay thế lệnh bị xử lý sai, giá mua tốt nhất có thể trèo lên cao hơn giá bán tốt nhất (`best_bid > best_ask`). Một thuật toán ngây thơ không có cổng kiểm tra sức khoẻ sổ sẽ nhìn thấy cơ hội "chênh lệch phi rủi ro" ảo và bắn liên tục lệnh mua đắt bán rẻ vào thị trường. Ngay cả khi sổ lệnh không bị hỏng, việc nhầm lẫn giữa **sổ L2** (gộp theo mức giá) và **sổ L3** (theo dõi từng lệnh riêng lẻ) sẽ che khuất **vị trí xếp hàng** (*queue position*). Ở cơ chế khớp giá–thời gian (*price-time priority*), một lệnh đứng cuối hàng chỉ được khớp khi toàn bộ khối lượng đứng trước nó đã bị quét sạch — tức là ngay trước khoảnh khắc giá sắp trượt bất lợi chống lại bạn. Những bài học về sai lệch trạng thái sổ và thiếu cổng chặn khẩn cấp từng góp phần dẫn tới thảm hoạ giao dịch tự động như sự cố Knight Capital năm 2012 (mất **\$440 triệu USD** trong `45` phút), thứ mà chúng ta tiếp tục rào chắn bằng cổng rủi ro ở [Chương 77](./chuong_77.md).

Chương này xây dựng hoàn chỉnh đường dẫn dữ liệu thị trường bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài) trong crate [code/ch75/src/main.rs](./code/ch75/src/main.rs). Kiến thức trong chương kết nối trực tiếp từ biểu diễn nhị phân và endianness ([Chương 03](./chuong_03.md)), kiểu liệt kê và so khớp mẫu vét cạn ([Chương 10](./chuong_10.md)), xử lý lỗi tường minh bằng `Result` ([Chương 11](./chuong_11.md)), danh sách và cây tìm kiếm cân bằng ([Chương 27](./chuong_27.md), [Chương 29](./chuong_29.md)–[Chương 30](./chuong_30.md)), kiểm thử tính chất tất định ([Chương 55](./chuong_55.md)) và nền tảng đo độ trễ HFT ([Chương 74](./chuong_74.md)). Dữ liệu sạch xuất ra từ tầng này là đầu vào trực tiếp cho bộ ghi–phát lại phiên ở [Chương 76](./chuong_76.md), lớp vi giá và cổng rủi ro ở [Chương 77](./chuong_77.md), tăng tốc phần cứng FPGA ở [Chương 79](./chuong_79.md), và hệ sinh thái HFT tích hợp ở [Chương 85](./chuong_85.md) (mọi thuật ngữ Việt–Anh được chuẩn hoá tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân tích bố cục dây nhị phân cố định kiểu ITCH, thứ tự byte big-endian và giải mã zero-copy không cấp phát.
- Thiết kế máy trạng thái phát hiện khe UDP với hàng đợi đệm và khôi phục đúng một lần mỗi khe.
- Xây dựng sổ lệnh L2 dùng `BTreeMap` với khoá đảo dấu bên mua, xoá mức rỗng và tính vi giá.
- Triển khai sổ lệnh L3 đồng bộ ba chỉ mục để theo dõi vị trí xếp hàng và chọn lọc bất lợi.
- Kiểm chứng bất biến sổ khoá, sổ chéo và tương đương L2 với L3 trên phiên mô phỏng tất định.

---

## Hình tượng hóa đời sống

Trước khi bước vào từng byte nhị phân và từng con trỏ cấu trúc cây, hãy hình dung toàn bộ đường ống dữ liệu thị trường qua ba mô hình quen thuộc ngoài đời thực: **biểu mẫu ô cố định**, **băng chuyền đánh số có hai luồng dự phòng**, và **kho hàng theo mức giá so với phiếu xếp hàng tại quầy**.

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│  1. GIAO THỨC NHỊ PHÂN = ĐIỀN VÀO Ô CỐ ĐỊNH, KHÔNG VIẾT BỨC THƯ VĂN XUÔI     │
│                                                                              │
│   JSON (~104 byte ở ví dụ này, quét ký tự & cấp phát ~1–5 µs):               │
│     {"seq":12345,"ts":1700000000000000000,"type":"add","id":999,...}         │
│                                                                              │
│   Nhị phân kiểu ITCH (đúng 42 byte cố định, giải mã zero-copy ~30–40 ns):    │
│     ┌──────┬────────┬────────┬────────┬───────┬───────┬────────┬────────┐    │
│     │ b'A' │  seq   │   ts   │   id   │  sym  │ side  │ price  │  qty   │    │
│     │ 1 B  │  8 B   │  8 B   │  8 B   │  4 B  │  1 B  │  8 B   │  4 B   │    │
│     └──────┴────────┴────────┴────────┴───────┴───────┴────────┴────────┘    │
│       0      1..9     9..17   17..25   25..29  29..30  30..38   38..42       │
│   Không tìm dấu ngoặc kép, không dò chữ cái. Chỉ kiểm biên 1 lần rồi đọc!    │
│                                                                              │
│  2. PHÁT HIỆN KHE UDP = BĂNG CHUYỀN ĐÁNH SỐ LIÊN TỤC + PHIẾU ĐÒI BÙ MỘT LẦN  │
│                                                                              │
│   Thùng hàng từ hai băng chuyền A và B:                                      │
│     ... 101, 102, 103, [▓▓▓ 104, 105 rơi khỏi băng chuyền], 106, 107 ...     │
│                         └───────┬───────┘                                    │
│                    Gửi ĐÚNG 1 phiếu xin phát lại (104..=105)                 │
│                                                                              │
│   [!] LỖI BÃO PHÁT LẠI: thấy 107 lại gào "thiếu 104-105!", thấy 108 lại gào! │
│     → Sập trạm phát lại! Phải ghi sổ `pending_gap = Some((104, 105))` để các │
│       thùng 106, 107 chỉ được cất vào kho đệm (`AwaitingRecovery`) và chờ.   │
│                                                                              │
│  3. SỔ LỆNH L2 vs L3 = TỔNG KHO THEO MỨC GIÁ vs SỐ THỨ TỰ XẾP HÀNG TẠI QUẦY  │
│                                                                              │
│   Sổ L2 — gộp tổng theo mức giá     Sổ L3 — giữ danh tính & thứ tự từng lệnh │
│   ┌─────────┬──────┬────────┐       ┌─────────┬────────────────────────────┐ │
│   │  84.00  │ 1000 │ 3 lệnh │       │  84.00  │ #1(500) -> #2(300) -> #3   │ │
│   │  83.90  │  450 │ 2 lệnh │       │  83.90  │ #8(250) -> #11(200)        │ │
│   └─────────┴──────┴────────┘       └─────────┴────────────────────────────┘ │
│                                                                              │
│   • Chỉ nhìn L2: chỉ thấy "ở giá 84.00 có 1.000 cổ phiếu".                   │
│   • Nhìn L3: lệnh #3 biết có 800 đơn vị ĐỨNG TRƯỚC mình (`queue_ahead=800`). │
│   • Khớp/huỷ bớt khối lượng: giữ nguyên chỗ đứng đầu hàng.                   │
│   • Huỷ rồi đặt lại (`Replaced`): mất sạch chỗ, bị đẩy xuống ĐUÔI hàng!      │
└──────────────────────────────────────────────────────────────────────────────┘
```

Hình tượng trên phơi bày trực diện ba nguyên tắc sống còn mà bạn sẽ thấy lặp lại xuyên suốt mã nguồn `ch75`: **bố cục bộ nhớ cố định** để tránh chi phí phân tích động, **trạng thái khôi phục có trí nhớ** để tách biệt phần đã yêu cầu phát lại khỏi phần chưa từng nhìn thấy, và **sự phân tầng thông tin L2/L3** nhằm dung hoà giữa tốc độ tổng hợp giá với độ chính xác tuyệt đối về vị trí xếp hàng.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Giao thức Nhị phân Trường Cố định, Endianness & Bố cục Dây Zero-Copy

Một bản tin dữ liệu thị trường cần trả lời câu hỏi tối giản: *lúc nào, mã chứng khoán nào, hành động gì (thêm, huỷ, khớp, thay thế), ở mức giá và khối lượng bao nhiêu?* Nếu dùng định dạng văn bản như JSON hay FIX phân tách bằng thẻ `|`/`=`, mỗi gói tin phải cõng thêm toàn bộ tên trường (`"price":`), dấu ngoặc, và chuỗi chữ số thập phân có độ dài thay đổi. Hệ quả là bộ phân tích phải lặp qua từng byte để tìm dấu phân cách, sinh hàng loạt nhánh rẽ phụ thuộc dữ liệu gây trượt dự đoán rẽ nhánh (*branch misprediction*), và thường xuyên phải chuyển chuỗi ASCII `"84.50"` sang số thông qua vòng lặp nhân 10 cộng dồn hoặc bộ phân tích dấu phẩy động.

Giao thức nhị phân kiểu **Nasdaq ITCH** đảo ngược hoàn toàn bài toán đó bằng cách **niêm phong cấu trúc trên dây mạng**: mọi bản tin bắt đầu bằng một tiền tố cố định 17 byte (1 byte mã loại bản tin, 8 byte số thứ tự `u64`, 8 byte dấu thời gian nanosecond `u64`), theo sau là phần thân có kích thước cố định cho từng loại:

| Mã bản tin | Ý nghĩa nghiệp vụ | Tổng kích thước (byte) | Các trường phần thân sau offset `17` |
|---|---|---:|---|
| `b'A'` | `AddOrder` — Thêm lệnh mới vào sổ | `42` | `id` (8 B, `17..25`), `symbol_id` (4 B, `25..29`), `side` (1 B, `29`), `price` (8 B, `30..38`), `quantity` (4 B, `38..42`) |
| `b'X'` | `CancelOrder` — Huỷ một phần hoặc toàn bộ | `29` | `id` (8 B, `17..25`), `cancel_quantity` (4 B, `25..29`) |
| `b'E'` | `Fill` — Khớp lệnh (*Execution*) | `37` | `id` (8 B, `17..25`), `quantity` (4 B, `25..29`), `price` (8 B, `29..37`) |
| `b'R'` | `Replaced` — Huỷ lệnh cũ và thay bằng lệnh mới | `45` | `old_id` (8 B, `17..25`), `new_id` (8 B, `25..33`), `price` (8 B, `33..41`), `quantity` (4 B, `41..45`) |

Có ba quyết định thiết kế mang tính sống còn ẩn sau bảng bố cục gọn nhẹ này:

1. **Giá cố định theo tick (`Price = i64`) thay cho `f64`**: Giá chứng khoán trên thị trường rời rạc theo bước giá (*tick size*), ví dụ `1 tick = 0,01` đơn vị tiền tệ (`84,50` lưu thành `8_450`). Số dấu phẩy động `f64` không biểu diễn chính xác các phân số thập phân như `0,1` hay `84,55` trong hệ nhị phân, làm các phép cộng trừ tích luỹ sai số làm tròn và khiến hai lệnh cùng mức giá không khớp khoá tra cứu. Hơn nữa, trong Rust `f64` cố tình không cài `Eq` hay `Ord` vì `NaN != NaN` — không thể dùng trực tiếp làm khoá cho `BTreeMap` hay `HashMap`. Dùng `i64` giữ trọn phép so sánh chính xác tuyệt đối và tận dụng đơn vị ALU số nguyên nhanh nhất của CPU. (Lưu ý `Price` có dấu `i64` cũng cho phép biểu diễn mức giá âm hợp lệ trong một số thị trường phái sinh/chênh lệch *calendar spread* hoặc quyền chọn cấu trúc).
2. **Thứ tự byte mạng Big-Endian (`from_be_bytes`) trên máy chủ Little-Endian**: Chuẩn giao thức mạng TCP/IP và các bản tin sàn giao dịch quy ước **Big-Endian** — byte có trọng số lớn nhất (MSB) nằm ở địa chỉ bộ nhớ thấp nhất (`b[1]`), giúp đọc dòng hex thô từ trái sang phải đúng như cách con người viết số. Ngược lại, hầu hết CPU máy chủ hiện đại (`x86_64`, `ARM64` chạy Linux/macOS) lưu số nguyên trong RAM theo **Little-Endian** (byte nhỏ nhất đứng trước). Nếu lập trình viên vô tình viết `u64::from_le_bytes`, một mức giá `8_450` (`0x0000_0000_0000_2102`) sẽ bị giải mã thành `0x0221_0000_0000_0000` (tức `153.403.400.000.000.000`) — một giá trị sai lệch hàng chục triệu tỷ lần mà trình biên dịch hoàn toàn không báo lỗi! Trên kiến trúc `x86_64`, lệnh `u64::from_be_bytes` biên dịch trực tiếp thành đúng một chỉ thị phần cứng `bswap` (`~1` chu kỳ xung nhịp).
3. **Kiểm tra biên hai tầng & giải mã không cấp phát (*zero-copy parsing*)**: Hàm `analyze(b: &[u8]) -> Result<FeedPacket, ParseError>` chỉ mượn một lát cắt bất biến trên vùng đệm nhận của card mạng, hoàn toàn không gọi `malloc`, không `Vec::new`, không `String`. Bước 1 kiểm tra `b.len() < 17` để đọc an toàn phần đầu chung `(kind, seq, timestamp_nanos)`. Bước 2 xác định độ dài bắt buộc `needed` theo `kind` rồi kiểm tra `b.len() < needed` trước khi bóc từng trường. Nhờ kiểm tra biên một lần ở đầu nhánh, trình tối ưu hoá LLVM của `rustc` chứng minh được mọi phép cắt lát `b[17..25]`, `b[30..38]` đều nằm trong giới hạn và loại bỏ phần lớn nhánh `panic` kiểm tra biên thừa ở thân hàm!

Điểm đánh đổi duy nhất của giao thức nhị phân cố định là **khả năng tiến hoá lược đồ (*schema evolution*)**: bạn không thể chèn thêm một trường tuỳ chọn giữa bản tin mà không làm lệch toàn bộ offset phía sau. Các sàn giải quyết bằng cách định nghĩa một mã loại bản tin mới (ví dụ thêm bản tin `b'F'` cho lệnh có gắn mã tổ chức) và thương lượng phiên bản giao thức ngay khi mở phiên kết nối.

```text
BỐ CỤC DÂY BIG-ENDIAN & DẤU VẾT BỘ NHỚ KHI GỌI `analyze(b: &[u8])` (`ch75`)
───────────────────────────────────────────────────────────────────────────────────────────

   [STACK của hàm gọi]                     [VÙNG ĐỆM NHẬN / RX RING — 42 BYTE LIÊN TIẾP]
   ┌───────────────────────┐               ┌───┬─────────────────┬─────────────────┬──────┐
   │ b: &[u8] (fat ptr)    │               │41 │00 00 ... 30 39  │17 97 ... 00 00  │ ...  │
   │  ptr ─────────────────┼──────────────►└───┴─────────────────┴─────────────────┴──────┘
   │  len = 42 (usize)     │                0  1               9                 17     42
   └───────────────────────┘               'A' seq=12345 (BE)   ts_nanos (BE)    payload
                                               │
   [TRONG THANH GHI CPU `x86_64`]              ▼
   1. Kiểm biên 1: `len >= 17` (OK)       2. `mov rax, [ptr+1]` → `bswap rax` ⇒ `seq = 12345`
   3. `kind == b'A'` ⇒ `needed = 42`      4. Kiểm biên 2: `len >= 42` (OK)
   5. Đọc `price = i64::from_be_bytes(b[30..38])`, `qty = u32::from_be_bytes(b[38..42])`
   6. Trả `Ok(FeedPacket)` nằm trọn trên STACK (`~48` byte, 0 phép cấp phát HEAP!)
```

---

### 2. Phát hiện Khe UDP, Chống Bão Phát lại & Chế độ Khôi phục (`GapDetector`)

Nếu tầng giải mã biến dòng byte thành `FeedPacket`, thì tầng thứ hai — **bộ phát hiện khe số thứ tự (`GapDetector`)** — chịu trách nhiệm biến một kênh UDP đa hướng (*multicast*) không đáng tin cậy thành một dòng sự kiện **đầy đủ, không trùng lặp và giữ đúng thứ tự nhân quả**.

Trên hạ tầng thật của các sở giao dịch chứng khoán, dữ liệu được phát đồng thời trên hai mạng vật lý tách biệt (**Feed A** và **Feed B**). Trong trạng thái bình thường, máy thu nhận cùng một số thứ tự hai lần: gói nào về trước được chấp nhận, gói về sau phải bị bỏ qua êm ái (`SeqOutcome::Duplicate`). Nhưng khi một gói bị rớt trên cả hai luồng, các gói có số thứ tự lớn hơn vẫn tiếp tục đổ về máy thu với tốc độ hàng trăm nghìn thông điệp mỗi giây. Nếu bạn chỉ kiểm tra đơn giản `if pkt.seq != expected_seq`, bạn sẽ rơi ngay vào **ba cạm bẫy kinh điển của hệ thống phân tán độ trễ thấp**:

- **Cạm bẫy 1 — Bão yêu cầu phát lại (*Retransmission Storm*)**: Khi thiếu gói `3..=5`, gói `6` đến làm lộ khe `3..=5`. Nếu gói `7`, `8`, `9`, ..., `10.000` đến sau tiếp tục so sánh `seq > expected_seq` (lúc này `expected_seq` vẫn kẹt ở `3`) và trả về `MissingMessages`, ứng dụng của bạn sẽ nã hàng nghìn gói tin yêu cầu phát lại cho cùng dải `3..=5` lên kênh TCP khôi phục của sàn — làm nghẽn cổ chai kênh khôi phục và có thể bị sàn tự động ngắt kết nối vì vi phạm giới hạn tốc độ (*rate limit*).
- **Cạm bẫy 2 — Kẹt vĩnh viễn khi gói UDP đến trễ tự về (*Out-of-order Packet Stall*)**: Giả sử mạng UDP đảo thứ tự làm gói `4` và `5` về trước gói `3`, nên bộ đệm giữ `{4, 5}` còn `expected_seq = 3`. Khi gói `3` về trễ một nhịp ngay sau đó, nếu mã xử lý chỉ tăng `self.expected_seq += 1` lên `4` thay vì đẩy qua **toàn bộ chuỗi liên tiếp đang nằm sẵn trong bộ đệm**, `expected_seq` sẽ nhảy sang `4` trong khi gói `4` đã nằm sẵn trong `buffered` — khiến bộ phát hiện đứng im mãi mãi trong chế độ khôi phục dù không còn thiếu bất kỳ gói nào!
- **Cạm bẫy 3 — Rút sớm vượt qua khe (`drain()` sai biên) và Bỏ quên khe thứ hai**: Nếu hàm `drain()` lấy phần tử nhỏ nhất trong `buffered` thay vì dừng tại `expected_seq`, khi gói `0` đã rút ra và bộ đệm đang giữ `{5, 6}` (thiếu `1..=4`), lệnh `drain()` sai sẽ rút nhầm gói `5` và `6` đưa vào sổ lệnh trước khi `1..=4` kịp đến — phá nát thứ tự nhân quả (ví dụ áp dụng lệnh `CancelOrder` trước khi lệnh `AddOrder` của nó kịp xuất hiện!). Ngược lại, trong lúc đang chờ khôi phục khe `3..=5`, nếu một sự cố mạng thứ hai làm rớt thêm gói `8` (gói `9` đến sau `7`), bộ phát hiện bắt buộc phải nhận ra khe mới `8..=8` và yêu cầu phát lại phần mới đó đúng một lần.

Cấu trúc `GapDetector` trong `ch75` giải quyết đồng thời cả ba cạm bẫy bằng đúng bốn biến trạng thái bất biến:

| Trường trạng thái | Kiểu dữ liệu | Ý nghĩa bất biến |
|---|---|---|
| `expected_seq` | `u64` | Biên liền mạch kế tiếp: mọi số thứ tự `< expected_seq` đều đã liên thông từ đầu phiên và sẵn sàng (hoặc đã) rút ra xử lý. |
| `buffered` | `BTreeMap<u64, FeedPacket>` | Hàng đợi sắp xếp chứa các bản tin chưa rút (gồm bản tin liền mạch chờ `drain()` và bản tin tương lai `> expected_seq` chờ lấp khe). |
| `highest_seen` | `Option<u64>` | Số thứ tự cao nhất từng nhận được — tạo mốc `known_until = highest_seen + 1` để phân biệt khe cũ đã xin với khe mới phát sinh phía sau. |
| `pending_gap` | `Option<(u64, u64)>` | Khoảng `(first, last)` đang chờ khôi phục; `Some(_)` nghĩa là đang ở chế độ khôi phục (`is_recovering() == true`). |

Hãy theo dõi vết thực thi từng bước của `GapDetector::new(0)` trên một luồng hỗn loạn có đủ cả mất gói hai lần (`3..=5` và `8`), gói trùng lặp, gói đảo thứ tự (`4` về trước `3`), và quá trình khôi phục hai pha (`fill_gap` + `drain`):

```text
DẤU VẾT THỰC THI `GapDetector` (khởi tạo `expected_seq = 0`, `highest_seen = None`)
───────────────────────────────────────────────────────────────────────────────────────────────
Bước | Gói vào | known_until | buffered.keys() | pending_gap  | expected_seq | Kết quả trả về
─────┼─────────┼─────────────┼─────────────────┼──────────────┼──────────────┼─────────────────
  1  | seq = 0 │     0       │ {0}             │ None         │ 0 → 1        │ InOrder
  2  | seq = 1 │     1       │ {0, 1}          │ None         │ 1 → 2        │ InOrder
  3  | seq = 2 │     2       │ {0, 1, 2}       │ None         │ 2 → 3        │ InOrder
  4  | seq = 6 │     3       │ {0..2, 6}       │ Some((3, 5)) │ 3            │ MissingMessages {3..=5, 3}
  5  | seq = 7 │     7       │ {0..2, 6, 7}    │ Some((3, 5)) │ 3            │ AwaitingRecovery (không bão!)
  6  | seq = 6 │     —       │ {0..2, 6, 7}    │ Some((3, 5)) │ 3            │ Duplicate (Feed B về muộn)
  7  | seq = 9 │     8       │ {0..2, 6, 7, 9} │ Some((3, 8)) │ 3            │ MissingMessages {8..=8, 1}
  8  | seq = 4 │    10       │ {0..2,4,6,7,9}  │ Some((3, 8)) │ 3            │ AwaitingRecovery (4 <= 10!)
  9  | drain() │     —       │ {4, 6, 7, 9}    │ Some((3, 8)) │ 3            │ Rút [0, 1, 2], DỪNG trước 3!
 10  | fill(3,5)│    —       │ {3,4,5,6,7,9}   │ Some((3, 8)) │ 3 → 8        │ Rút tiếp được [3..=7], vẫn giữ 9
 11  | fill(8) │     —       │ {8, 9}          │ None         │ 8 → 10       │ Thoát khôi phục (`expected > 8`),
     |         │             │                 │              │              │ `drain()` rút sạch [8, 9]!
```

Nhìn vào bước 8 và bước 10 ở bảng vết trên, ta thấy rõ sức mạnh của điều kiện `if seq_no <= known_until` kết hợp với vòng lặp `while self.buffered.contains_key(&self.expected_seq)` trong `advance()`: gói `4` tới trễ sau gói `9` vẫn thoả mãn `4 <= 10` nên không bao giờ phát sinh thêm yêu cầu phát lại giả, đồng thời được cất vào `buffered` để khi gói `3` và `5` cập bến ở bước 10, `expected_seq` nhảy vọt một mạch từ `3` lên `8` qua toàn bộ phần `{3, 4, 5, 6, 7}` đã đệm sẵn!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết của bạn về máy trạng thái `GapDetector` qua ba tình huống sau:

1. Giả sử `GapDetector::new(0)` đã nhận `0, 1, 2` rồi nhận thẳng gói `6` (tạo khe `3..=5`). Ngay sau đó, mạng UDP truyền gói `4` đến muộn (do đi đường vòng). Ở dòng `if seq_no <= known_until`, biểu thức đánh giá ra `true` hay `false`? Nếu ta viết nhầm điều kiện thành `if self.is_recovering()`, lỗi gì sẽ xảy ra ở bước nhận gói `9` (khi mất gói `8`)?
2. Nếu ở hàm `advance()`, lập trình viên chỉ viết `self.expected_seq += 1` thay vì vòng lặp `while self.buffered.contains_key(&self.expected_seq)`, điều gì xảy ra trong chuỗi `[0, 1, 2, 4, 5, 3, 6, 7]`?
3. Giả sử phiên bắt đầu tại `0`, nhận được `0` rồi `drain()` trả về `[0]`. Sau đó mạng nhảy cóc tới `5` và `6`. Tại sao `drain()` bắt buộc phải kiểm tra `*entry.key() >= self.expected_seq` chứ không được dựa vào `self.buffered.is_empty()`?

- **Phân tích**:
  1. Khi gói `6` đã được xử lý, `highest_seen = Some(6)`, nên lúc gói `4` đến, `known_until = (6 + 1).max(3) = 7`. Do `4 <= 7` đánh giá `true`, gói `4` được đệm lại âm thầm với `SeqOutcome::AwaitingRecovery`. Ngược lại, nếu viết nhầm `if self.is_recovering()`, thì khi gói `9` (sau khi đã mất gói `8`) tới trong lúc `pending_gap = Some((3, 5))` chưa đóng, hệ thống sẽ nuốt chửng gói `9` vào `AwaitingRecovery` mà **không bao giờ xin phát lại gói `8`** — khiến cả đường ống treo vĩnh viễn tại `expected_seq = 8` sau khi `3..=5` về đủ!
  2. Khi gói `3` về sau `4, 5`, `expected_seq` chỉ nhích từ `3` lên `4`. Sau đó gói `6` và `7` đến khi `expected_seq == 4`, chúng thấy gói `4` nằm sẵn trong `buffered` nhưng `expected_seq` không bao giờ tự đi qua `4, 5` nữa, làm `pending_gap = Some((3, 5))` kẹt vĩnh viễn ở trạng thái `is_recovering() == true`!
  3. Bởi vì `buffered` chứa đồng thời cả hai loại bản tin: những bản tin `< expected_seq` đã liền mạch chờ được rút ra, và những bản tin tương lai `>= expected_seq` (`5, 6`) đang nằm chờ lấp khe `1..=4`. Chỉ dừng tại `*entry.key() >= self.expected_seq` mới giữ được bất biến nhân quả tuyệt đối: không một bản tin nào phía sau khe có thể chạm vào sổ lệnh trước khi khe được lấp.
</details>

---

### 3. Sổ Lệnh Tổng hợp L2 (`L2Book`): Khoá Đảo Dấu, Mức Rỗng, Vi Giá & Phát Hiện Sổ Chéo

Sau khi `GapDetector::drain()` nhả ra các bản tin sạch đúng thứ tự, tầng tiếp theo là **Sổ lệnh (*Order Book*)**. Ở mức độ chi tiết thứ hai (**Level 2 — L2**), sổ lệnh tổng hợp toàn bộ khối lượng và số lượng lệnh đang treo theo từng **mức giá** (*price level*) tách riêng hai phía **Mua (*Bids*)** và **Bán (*Asks*)**. Khoảng `95%` chiến lược định hướng giá và kiểm soát rủi ro chỉ cần thông tin L2 vì cấu trúc này gọn nhẹ hơn L3 rất nhiều và cho phép tra cứu tức thời các mức giá đứng đầu.

Tại sao `L2Book` trong `ch75` chọn `BTreeMap<Price, (u64, u32)>` làm lõi lưu trữ thay vì `HashMap`? Có ba lý do kỹ thuật trực tiếp:

1. **Thứ tự sắp xếp sẵn sàng cho đỉnh sổ (`best_bid`, `best_ask`, `top_levels`)**: Trong `HashMap`, để tìm giá mua cao nhất hay `5` mức giá tốt nhất mỗi bên, bạn phải quét toàn bộ $O(L)$ khoá hoặc duy trì thêm một cấu trúc heap phụ đồng bộ phức tạp. Ngược lại, `BTreeMap` luôn giữ các mức giá ở trạng thái đã sắp xếp bên trong các nút B-Tree liền kề bộ nhớ (tốt cho cache L1/L2 hơn nhiều so với cây nhị phân cổ điển), cho phép thêm/xoá mức giá trong $O(\log L)$ và đọc `top_levels(n)` chỉ bằng việc lặp đúng `n` phần tử đầu tiên.
2. **Thủ thuật đảo dấu khoá bên mua (`-price`)**: Rust sắp xếp `BTreeMap` theo thứ tự tăng dần. Với bên bán (`asks`), giá càng thấp càng tốt cho người mua — nên lưu thẳng khoá `price` giúp `.keys().next()` trả về ngay `best_ask` (giá thấp nhất). Với bên mua (`bids`), giá càng **cao** càng tốt — nên thay vì lặp ngược `.rev()` ở mọi chỗ đọc, `L2Book` lưu khoá **đảo dấu `-price`**. Khi `-8_400 < -8_390`, phép duyệt tăng dần `.iter().take(n)` của `bids` tự động trả về giá cao nhất (`8_400`) trước, kế đến `8_390`, đối xứng hoàn toàn với `asks`! (Trong hệ thống nhận đầu vào mạng chưa kiểm soát biên tuyệt đối, cần thêm kiểm tra `price != i64::MIN` bằng `checked_neg` để tránh tràn số khi đảo dấu cực biên âm).
3. **Tính tất định tuyệt đối cho phát lại ([Chương 76](./chuong_76.md))**: Trong Rust, `HashMap` sử dụng bộ sinh băm ngẫu nhiên `RandomState` theo từng lần khởi chạy tiến trình. Nếu một hệ thống giao dịch duyệt `HashMap` để tổng hợp chỉ báo hoặc xuất dữ liệu, hai lần chạy trên cùng một tệp ghi phiên có thể cho hai thứ tự khác nhau, làm biến mất khả năng tái lập lỗi. `BTreeMap` bảo đảm thứ tự duyệt **tất định từng bit** trên mọi máy chủ và mọi lần chạy.

Cũng cần hiểu giới hạn của `BTreeMap`: trong các sàn giao dịch có dải giá dao động hẹp và cố định theo bước tick (ví dụ hợp đồng tương lai chỉ giao dịch quanh vài nghìn tick trong ngày), các hệ thống HFT sản xuất thường thay `BTreeMap` bằng **mảng phẳng đánh chỉ số theo tick** (*flat tick-indexed array / ring buffer*) kết hợp mặt nạ bit (*bitmask / bitset*) để đạt độ phức tạp $O(1)$ thực sự ở mọi thao tác thêm/huỷ/tìm đỉnh. Đổi lại, mảng phẳng tốn bộ nhớ tỉ lệ với độ rộng dải giá và phức tạp hơn khi giá dịch chuyển mạnh qua nhiều bậc, nên `BTreeMap` là cấu trúc chuẩn mực đa năng cho cổ phiếu có bước giá mở và tiền mã hoá.

Hai bất biến nghiêm ngặt bảo vệ tính đúng đắn của `L2Book`:

- **Bất biến xoá mức rỗng (`e.0 == 0`)**: Khi lệnh cuối cùng ở mức giá `8_400` bị huỷ hoặc khớp hết, khối lượng mức giá tụt về `0`. Nếu bạn chỉ trừ `e.0` về `0` mà quên gọi `map.remove(&key)`, thì `best_bid()` vẫn sẽ trả về `Some(8_400)` — khiến chiến lược định giá quanh một mức giá ma không còn giọt thanh khoản nào! Do đó `L2Book::reduce` dùng `saturating_sub` chống tràn âm và bắt buộc xoá sạch nút khỏi cây ngay khi `e.0 == 0`.
- **Vi giá (`micro_price`) và Cảnh báo Sổ Chéo (`is_crossed`)**: Giá giữa (*mid-price*) $\frac{P_{\text{bid}} + P_{\text{ask}}}{2}$ bỏ qua sự chênh lệch lực cung–cầu ở hai đầu sổ. Nếu bên mua đang xếp `900` đơn vị ở `84.00` trong khi bên bán chỉ còn mỏng manh `100` đơn vị ở `84.10`, áp lực mua chưa được giải toả sẽ đẩy giá thị trường tiến sát về phía bên bán (`84.10`). Công thức **vi giá** (*micro-price*) dùng **trọng số nghịch đảo** (giá bên này nhân với khối lượng bên kia):

$$P_{\text{micro}} = \frac{P_{\text{bid}} \cdot Q_{\text{ask}} + P_{\text{ask}} \cdot Q_{\text{bid}}}{Q_{\text{bid}} + Q_{\text{ask}}}$$

Thay số vào ví dụ trên ta được $\frac{8400 \cdot 100 + 8410 \cdot 900}{1000} = 8409.0$ (`84.09`), lệch sát về mức bán `84.10` đúng với trực giác kinh tế lượng. Cuối cùng, lớp kiểm soát chất lượng dữ liệu phân tách rõ hai trạng thái biên dựa trên độ chênh lệch `spread = best_ask - best_bid`:
- **Sổ khoá (*Locked Book* — `spread == 0`)**: Giá mua cao nhất bằng đúng giá bán thấp nhất. Hiếm gặp trên khớp lệnh liên tục nhưng hợp lệ ở một số cơ chế phiên định kỳ hoặc sàn phân mảnh trước khi định tuyến.
- **Sổ chéo (*Crossed Book* — `spread < 0`)**: Giá mua cao hơn giá bán (`best_bid > best_ask`). Trong một động cơ khớp lệnh giá–thời gian hợp lệ, hai lệnh giao cắt nhau phải khớp ngay lập tức chứ không bao giờ được phép cùng nằm trên sổ! Do đó sổ chéo **luôn luôn** là bằng chứng thép của dữ liệu bị hỏng, mất bản tin huỷ lệnh, hoặc trễ đồng bộ — động cơ phải kích hoạt cầu dao ngắt mạch (`!is_healthy()`) và **ngừng giao dịch ngay lập tức** thay vì tưởng bở đó là cơ hội ăn chênh lệch.

```text
BỐ CỤC BỘ NHỚ `L2Book` (`ch75`) — KHOÁ ĐẢO DẤU BÊN MUA & XOÁ MỨC RỖNG
───────────────────────────────────────────────────────────────────────────────────────────

   bids: BTreeMap<Price, (u64, u32)>            asks: BTreeMap<Price, (u64, u32)>
   (lưu `-price` để nút đầu luôn là ĐỈNH MUA)   (lưu `+price` để nút đầu luôn là ĐỈNH BÁN)
   ┌───────────────────────────┐                ┌───────────────────────────┐
   │  key = -8_400 → (900, 2)  │ ◄─ best_bid()  │  key = +8_410 → (100, 1)  │ ◄─ best_ask()
   │  key = -8_390 → (300, 1)  │    (-(-8400))  │  key = +8_420 → (450, 3)  │    (+8410)
   │  key = -8_380 → (150, 1)  │                │  key = +8_430 → (200, 1)  │
   └───────────────────────────┘                └───────────────────────────┘
         ▲                                            ▲
         └────────────── spread = 8410 - 8400 = +10 ──┘ (> 0 ⇒ Sổ lành mạnh `is_healthy()`)

   • Nếu `reduce(Buy, 8_400, 900, true)` làm khối lượng về `0`:
     `bids.remove(&(-8_400))` thực thi tức thì → `best_bid()` tụt chuẩn xác xuống `8_390`!
   • Tính `micro_price()` = (8400 × 100 + 8410 × 900) / (900 + 100) = 8409.0 (lệch về phía mỏng).
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm tra ba bẫy logic khi xây dựng và vận hành `L2Book`:

1. Nếu trong `L2Book::reduce`, bạn bỏ qua bước `map.remove(&key)` khi `e.0 == 0` để "tối ưu hiệu năng tránh xoá nút trên BTreeMap", hậu quả dây chuyền nào sẽ xảy ra cho `best_bid()`, `spread()` và `micro_price()`?
2. Tại mức giá tốt nhất, nếu bên mua có `84.00 × 100` và bên bán có `84.10 × 900`, giá trị `micro_price()` tính ra là bao nhiêu tick, và vì sao nó thấp hơn giá giữa `84.05`?
3. Giả sử một lập trình viên đề xuất tận dụng mọi thời điểm `is_crossed() == true` để tự động bắn đồng thời một lệnh bán ở `best_bid` và một lệnh mua ở `best_ask` hòng thu lợi nhuận chênh lệch âm. Vì sao chiến lược này gần như chắc chắn tự sát trong giao dịch thật?

- **Phân tích**:
  1. Khi mức `8_400` hết khối lượng nhưng khoá `-8_400` vẫn nằm lì trong `bids` với giá trị `(0, 0)`, `best_bid()` vẫn trả về `Some(8_400)` thay vì tụt xuống `8_390`. Sai lệch kéo theo `spread()` phản ánh chênh lệch hẹp giả tạo, và trong `micro_price()`, đóng góp `m.quantity == 0` làm kết quả ghim cứng tại `m.price` (`8_400.0`) dù thực tế mức giá đó đã hoàn toàn trống rỗng! Nếu `asks` cũng kẹt một nút `(0, 0)`, `total == 0.0` khiến `micro_price()` mù hoàn toàn (`None`).
  2. Theo công thức trọng số nghịch đảo: $P_{\text{micro}} = \frac{8400 \cdot 900 + 8410 \cdot 100}{100 + 900} = \frac{7\,560\,000 + 841\,000}{1000} = 8401.0$ tick (`84.01`). Vì bên bán chất đống `900` đơn vị đè xuống trong khi bên mua chỉ chống đỡ bằng `100` đơn vị, áp lực bán áp đảo kéo giá trị công bằng ước lượng về sát mức mua `84.00`.
  3. Bởi vì trên sàn thật có khớp lệnh tập trung, sổ **không thể** tồn tại trạng thái mua `85.00` cao hơn bán `84.00` cùng lúc; mức `84.00` bên bán thực chất đã bị ai đó ăn mất từ trước nhưng gói tin `Fill` hoặc `CancelOrder` đó bị rớt trên mạng UDP của bạn! Khi bạn gửi lệnh mua ở `84.00`, lệnh sẽ treo vô ích hoặc khớp ở giá thị trường bất lợi hơn nhiều, còn lệnh bán ở `85.00` không có người mua thực — để lại cho bạn vị thế một chân trần trụi và rủi ro lỗ trực tiếp.
</details>

---

### 4. Sổ Lệnh Từng Lệnh L3 (`L3Book`): Đồng Bộ Ba Chỉ Mục, Vị Trí Hàng Đợi & Chọn Lọc Bất Lợi

Sổ lệnh L2 cho biết *ở mức giá `84.00` đang có tổng cộng `1.000` cổ phiếu từ `3` lệnh*. Nhưng khi bạn là một nhà tạo lập thị trường (*market maker*) vừa đặt lệnh mua `#3` khối lượng `200` cổ phiếu ở đúng mức `84.00`, L2 hoàn toàn câm lặng trước câu hỏi quyết định thắng thua của bạn: **có bao nhiêu cổ phiếu đang xếp hàng phía trước lệnh `#3` của tôi?**

Trên hầu hết sàn giao dịch áp dụng luật ưu tiên **Giá – Thời gian** (*Price-Time Priority / FIFO*), mọi lệnh đặt cùng mức giá được xếp vào một hàng đợi thứ tự thời gian đến: ai đến trước được khớp trước. Nếu trước lệnh `#3` đã có `#1` (`500` cổ phiếu) và `#2` (`300` cổ phiếu), thì `queue_position(3) == 2` và `queue_ahead(3) == 800`. Hệ quả kinh tế cực kỳ sắc bén của con số `queue_ahead` mang tên **Chọn lọc bất lợi (*Adverse Selection*)**:

- Khi giá chuẩn bị bật **tăng** mạnh, chỉ những lệnh bán nhỏ lẻ hoặc vội vã mới chạm tới đỉnh sổ mua `84.00`, nghĩa là chỉ lệnh `#1` ở đầu hàng được khớp trước khi cả thị trường kéo nhau chạy lên `84.05`. Lệnh `#3` ở cuối hàng **bị bỏ lại không khớp**, hụt mất kèo thắng.
- Ngược lại, khi một dòng tin xấu khiến bên bán ồ ạt xả hàng nghìn cổ phiếu xuyên thủng mức `84.00` xuống `83.80`, dòng lệnh chủ động sẽ nuốt trọn `500` của `#1`, `300` của `#2` và **khớp luôn `200` của `#3`** ngay khoảnh khắc thị trường sụp giá! Đứng ở cuối hàng đồng nghĩa với việc bạn bị khớp ít ở kèo đúng và bị khớp đủ ở kèo sai.

Điều đó lý giải vì sao hai thao tác tưởng giống nhau trên bề mặt lại có giá trị hoàn toàn trái ngược nhau trong giao thức L3:
1. **Giảm một phần khối lượng (`CancelOrder` một phần hoặc `Fill` một phần)**: Số lượng còn lại của lệnh giảm (`l.remaining -= qty`), lệnh **vẫn giữ nguyên chỗ đứng trong hàng đợi FIFO** (`done == false`). Đây là lý do các thuật toán tạo lập tinh vi ưu tiên gửi lệnh cắt giảm khối lượng thay vì huỷ rồi đặt mới.
2. **Thay thế lệnh (`Replaced` — sửa giá hoặc tăng khối lượng, huỷ-và-đặt-lại)**: Trong mô hình L3 chuẩn, `Replaced` tương đương với việc xoá vĩnh viễn `old_id` khỏi hàng và đẩy `new_id` xuống **cuối hàng** của mức giá mới (ngay cả khi mức giá không đổi!). Một thao tác sửa lệnh thiếu cân nhắc đủ sức xoá sạch lợi thế tốc độ bạn giành được lúc đầu phiên.

Để trả lời đồng thời cả ba truy vấn — tra cứu lệnh theo `OrderId` trong $O(1)$ khi nhận `CancelOrder`/`Fill`, tính `queue_position`/`queue_ahead` theo thứ tự FIFO, và xuất ảnh chụp L2 nhất quán trong $O(\log L)$ — cấu trúc `L3Book` trong `ch75` duy trì đồng bộ **ba cấu trúc dữ liệu song hành**:

```text
KIẾN TRÚC ĐỒNG BỘ BA CHỈ MỤC CỦA `L3Book` (`ch75`) & VẾT QUYỀN SỞ HỮU STACK/HEAP
───────────────────────────────────────────────────────────────────────────────────────────

   1. `orders: HashMap<OrderId, L3Order>` (tra cứu O(1) theo mã lệnh)
      ┌────────────────────────────────────────────────────────────────┐
      │  id=1 ──► { side: Buy, price: 8400, remaining: 500 }           │
      │  id=2 ──► { side: Buy, price: 8400, remaining: 300 }           │
      │  id=3 ──► { side: Buy, price: 8400, remaining: 200 }           │
      └────────────────────────────────────────────────────────────────┘
             ▲
             │  BẤT BIẾN ĐỒNG BỘ TUYỆT ĐỐI GIỮA 3 CHỈ MỤC:
             ▼  ∀ level (s, p): sum(orders[id].remaining for id in queue[(s,p)]) == l2.qty_at(s, p)
   2. `queue: BTreeMap<(Side, Price), Vec<OrderId>>`
      Stack header: ptr|len|cap  ──► [HEAP Vec]: [ 1 , 2 , 3 ]   (index 0 = đầu hàng FIFO)
      Sau khi `Fill(id=1, qty=200)`:
        • `orders[1].remaining` = 300 (> 0) ⇒ `done = false`
        • `queue[(Buy, 8400)]` VẪN LÀ `[1, 2, 3]` (`queue_position(1) == 0`, GIỮ CHỖ!)
        • `l2.reduce(Buy, 8400, 200, false)` ⇒ tổng L2 còn `800`, `order_count` VẪN LÀ `3`!
      Sau khi `Replaced(old_id=1, new_id=4, price=8400, qty=300)`:
        • Xoá `1` khỏi `orders`, `queue` và trừ `l2` (`remove_order = true`)
        • Đẩy `4` vào CUỐI Vec ⇒ [HEAP Vec]: [ 2 , 3 , 4 ]
        • `queue_position(4) == 2`, `queue_ahead(4) == 300 + 200 = 500` (MẤT SẠCH ƯU TIÊN!)

   3. `l2: L2Book` (ảnh chụp tổng hợp gia tăng luôn khớp từng đơn vị với `orders`)
```

Lưu ý một chi tiết thiết kế quan trọng về độ phức tạp trong `L3Book::remove_from_queue`: hàm dùng `Vec::retain(|&x| x != id)` rồi kiểm tra `if h.is_empty() { self.queue.remove(&(c, g)); }`. Phép dọn nút rỗng khỏi `BTreeMap` ngăn chặn rò rỉ bộ nhớ dần theo thời gian khi phiên giao dịch chạy qua hàng triệu mức giá khác nhau trong ngày. Đối với một mức giá có số lượng lệnh đồng thời vừa phải ($K \le 50$), `Vec<OrderId>` nằm liền kề trong đúng một vài dòng cache (`cache line`) nên thao tác `retain` và `position` nhanh hơn danh sách liên kết con trỏ rời rạc rất nhiều. Khi mở rộng cho thị trường siêu thanh khoản nơi một mức giá có hàng chục nghìn lệnh treo, kỹ sư mới nâng cấp lớp hàng đợi này sang **danh sách liên kết kép nhúng trong mảng cấp phát trước** (*slab-allocated intrusive doubly-linked list* như đã thảo luận ở [Chương 27](./chuong_27.md) và [Chương 74](./chuong_74.md)) để đạt xoá lệnh theo `OrderId` trong $O(1)$ tuyệt đối.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm tra ba bất biến tinh vi trong đồng bộ L2/L3:

1. Tại dòng `self.l2.reduce(c, g, filled, done)` bên trong `L3Book::apply`, tham số bool `done` (`l.remaining == 0`) quyết định việc có giảm `order_count` hay không. Chuyện gì xảy ra nếu ta luôn truyền `true` mỗi khi nhận được một bản tin `Fill` một phần?
2. Trên mức giá mua `8_400`, hàng đợi đang là `[#1(500), #2(300), #3(200)]`. Điều gì xảy ra với `queue_ahead(3)` nếu lệnh `#2` bị huỷ toàn bộ? Điều gì xảy ra với `queue_ahead(3)` nếu có một lệnh `#5(900)` mới đặt thêm ở `8_400`?
3. Trong bài kiểm thử `l3_and_l2_stay_consistent_over_a_long_session`, vì sao kiểm tra mỗi bước `s.l2.is_healthy()` kèm đối chiếu lại toàn bộ khối lượng từng mức giá từ `s.orders` sang một `L2Book` mới dựng lại lại là phép kiểm thử bất biến mạnh nhất cho cả tầng L3?

- **Phân tích**:
  1. Nếu một lệnh `500` đơn vị bị khớp làm `5` lần (mỗi lần `100` đơn vị) và ta truyền `remove_order = true` ở cả `5` lần, bộ đếm `order_count` của `L2Book` bị trừ `1` ngay ở lần đầu (từ `1` xuống `0`) dù lệnh đó vẫn còn `400` đơn vị đang treo trên sổ! Hệ quả là `top_levels` báo một mức giá còn khối lượng `400` nhưng `order_count = 0` — một trạng thái phi lý làm sai lệch mọi chiến lược đếm mật độ lệnh. Chỉ khi `l.remaining == 0` mới được giảm `order_count`.
  2. Khi `#2(300)` bị huỷ toàn bộ, phần đứng trước `#3` giảm từ `500 + 300 = 800` xuống còn `500` (tiến lên vị trí `1`). Ngược lại, lệnh `#5(900)` đặt sau được chèn vào **cuối** hàng (`[#1, #3, #5]`), nên `queue_ahead(3)` hoàn toàn **không đổi** (`500`).
  3. Bởi vì `L3Book` biến đổi trạng thái tăng dần (*incremental state machine*) qua hàng nghìn sự kiện thêm, khớp một phần, khớp hết và huỷ. Nếu tồn tại bất kỳ sai sót nào ở phép kẹp khối lượng (`min`), xoá mức rỗng, giảm `order_count`, hay quên xoá lệnh đã hết khỏi `orders`, sai số nhỏ sẽ tích luỹ làm `s.l2` trôi lệch khỏi tổng hợp trực tiếp từ `s.orders`. Dựng lại từ đầu rồi đối chiếu toàn diện buộc mọi quy tắc chuyển trạng thái phải bảo toàn bất biến tổng đại số sau `3.000` bước biến đổi.
</details>

---

### 5. Bảng Đối Chiếu Liên Ngôn Ngữ (`C / C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Khi đưa cùng bài toán xây dựng đường ống dữ liệu thị trường — giải mã nhị phân tốc độ cao, quản lý máy trạng thái khe UDP và đồng bộ hai sổ lệnh L2/L3 — lên bốn hệ sinh thái ngôn ngữ công nghiệp phổ biến (`C / C++`, `Python`, `Go`, `Rust 2024`), sự đánh đổi giữa kiểm soát phần cứng, độ trễ đuôi và an toàn bộ nhớ thể hiện rõ rệt:

| Tiêu chí kỹ thuật | `C / C++` (C++20 / Low-Latency HFT) | `Python` (CPython / PyPy / Nghiên cứu) | `Go` (Dịch vụ mạng & Hạ tầng sàn) | `Rust 2024` (`ch75` — Hệ thống thuần `std`) |
|---|---|---|---|---|
| **Phân tích nhị phân Zero-Copy & Endianness** | Ép kiểu con trỏ `*reinterpret_cast<const Msg*>(buf)` + `be64toh`; rất nhanh nhưng vi phạm **strict aliasing** hoặc **unaligned access** là *Undefined Behavior* âm thầm. | Dùng `struct.unpack_from(">cQQ...", buf)`; phải đóng gói đối tượng Python (*box*) trên heap cho từng trường nguyên thuỷ, chậm hàng chục lần. | Dùng `encoding/binary.BigEndian.Uint64(b[1:9])`; an toàn biên nhưng thiếu `enum` tổng đại số (*sum type*) để nhóm gọn `Message`. | `u64::from_be_bytes(b[i..i+8].try_into().unwrap())` sau kiểm biên tường minh: biên dịch về `bswap` ngang C++, **0 UB**, **0 cấp phát**. |
| **Độ trễ Đuôi (p99.9) & Bộ nhớ** | Không có Garbage Collector, kiểm soát tuyệt đối cấp phát tĩnh; nhưng dễ dính lỗi *use-after-free* hoặc rò rỉ bộ nhớ ở vòng đệm `GapDetector`. | Có GIL và GC chu kỳ; không phù hợp cho đường nóng thời gian thực dưới microsecond, chủ yếu dùng chạy lại phân tích ngoại tuyến. | Bộ thu gom rác (*Stop-the-world / Concurrent GC*) tạo gai trễ hàng trăm microsecond khi bản đồ `L3Book` chứa hàng triệu lệnh sống. | Không GC; vòng đời `Ownership` giải phóng nút `BTreeMap` / `HashMap` ngay tại điểm rơi, giữ độ trễ đuôi phẳng lặng. |
| **Máy trạng thái Khe & Tính Vét cạn** | `enum class` + `switch` có thể quên nhánh nếu thiếu cờ `-Werror=switch`; dễ sót biến trạng thái gây bão phát lại. | Rẽ nhánh động theo chuỗi hoặc `Enum`; nhánh xử lý sai `AwaitingRecovery` chỉ lộ khi luồng thực thi vô tình chạy trúng nhánh đó. | Thiếu kiểu tổng mang dữ liệu như `MissingMessages { from, to, count }`, phải trả struct nhiều trường kèm cờ hợp lệ dễ dùng nhầm. | `enum SeqOutcome` + `match` bắt buộc vét cạn toàn bộ biến thể ngay lúc biên dịch; sai chữ ký hoặc thiếu nhánh bị từ chối tức thì. |
| **Sổ lệnh & Tính Tất định** | `std::map` (Red-Black tree) tất định nhưng cấp phát từng nút rời rạc trên heap gây phân mảnh cache hơn B-Tree. | `dict` giữ thứ tự chèn (không sắp theo giá); muốn giữ thứ tự giá phải dùng `SortedDict` bên ngoài hoặc heap phụ. | `map` của Go **cố tình ngẫu nhiên hoá thứ tự duyệt** mỗi vòng lặp — dùng nhầm để duyệt mức giá hay đối chiếu sẽ hỏng tính tất định. | `BTreeMap` lưu nhiều khoá liền kề trong một nút B-Tree, cho cả thứ tự giá tự nhiên lẫn tính tất định bit-for-bit khi phát lại. |
| **Đường cong An toàn vs Hiệu năng** | Đạt hiệu năng trần tuyệt đối nhưng chi phí bảo trì an toàn bộ nhớ hoàn toàn phụ thuộc kỷ luật đội ngũ và sanitizer. | Năng suất cao để thử nghiệm ý tưởng tín hiệu nhưng buộc viết lại bằng C++/Rust khi lên sàn thật. | Dễ học và nhanh dựng gateway kết nối, nhưng hạn chế tối ưu siêu thấp ở tầng sổ lệnh triệu lệnh/giây. | Kết hợp an toàn bộ nhớ tuyệt đối (`#![forbid(unsafe_code)]`) với mã máy gốc không GC trên cùng một ngôn ngữ duy nhất. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giải mã sai thứ tự byte hoặc cắt lát thiếu kiểm biên làm panic đường nóng**:
   - ❌ **Đối mẫu**: Dùng `from_le_bytes` trên dữ liệu mạng big-endian hoặc đọc thẳng `b[30..38]` trước khi kiểm tra độ dài gói tin theo từng loại bản tin — dẫn tới giá trị sai lệch hàng triệu lần hoặc làm sập tiến trình bằng `panic!` khi gặp gói tin bị cắt cụt từ mạng.
   - ✅ **Chuẩn mực**: Kiểm tra độ dài phần đầu chung `17` byte trước, tra độ dài tối thiểu theo mã `kind` (`42`, `29`, `37`, `45`), rồi mới giải mã bằng `from_be_bytes` và trả về `Result<FeedPacket, ParseError>` thuần tuý không hoảng loạn.
2. **Báo khe lặp lại vô hạn hoặc cho phép `drain()` vượt qua khe đang thiếu**:
   - ❌ **Đối mẫu**: Mỗi khi nhận `seq > expected_seq` đều trả về `MissingMessages { from: expected_seq, .. }`, chỉ tăng `expected_seq += 1` khi gói kế tiếp đến, và rút từ đầu `BTreeMap` không chặn biên — tạo bão yêu cầu phát lại làm sập sàn và đẩy bản tin tương lai vào sổ trước quá khứ.
   - ✅ **Chuẩn mực**: Ghi nhận vùng đang khôi phục bằng `pending_gap: Option<(u64, u64)>` cùng `highest_seen`, phát `SeqOutcome::MissingMessages` **đúng một lần** cho mỗi khoảng chưa từng xin, đẩy `expected_seq` bằng vòng lặp `while` qua toàn bộ phần đã đệm liền mạch, và dừng `drain()` nghiêm ngặt tại `expected_seq`.
3. **Biểu diễn giá chứng khoán bằng `f64` và lưu sổ lệnh bằng `HashMap`**:
   - ❌ **Đối mẫu**: Lưu giá dưới dạng `f64` (`84.50`) và dùng `HashMap<u64, Level>` cho mức giá — khiến so sánh bằng giá bị trượt bởi sai số làm tròn nhị phân, phải tự cài hàm so sánh nổi để tìm đỉnh sổ, và mất hoàn toàn tính tất định khi duyệt ảnh chụp.
   - ✅ **Chuẩn mực**: Quy chuẩn giá về số nguyên cố định theo tick (`type Price = i64`), lưu hai phía trong `BTreeMap<Price, (u64, u32)>` với khoá đảo dấu `-price` cho bên mua, xoá sạch khoá ngay khi khối lượng về `0`, và dừng giao dịch tức thời khi `is_crossed()`.
4. **Dùng `Replaced` (huỷ-và-đặt-lại) khi chỉ muốn giảm bớt khối lượng lệnh đang treo**:
   - ❌ **Đối mẫu**: Khi muốn hạ quy mô lệnh mua từ `500` xuống `200`, gửi thông điệp thay thế tạo mã mới và đẩy lệnh xuống cuối hàng đợi L3 — tự tay vứt bỏ ưu tiên thời gian và rước lấy rủi ro chọn lọc bất lợi.
   - ✅ **Chuẩn mực**: Phân biệt rạch ròi `CancelOrder` một phần / `Fill` một phần (`done == false`, giữ nguyên vị trí trong `Vec<OrderId>` và giữ `order_count` trên L2) với `Replaced` (huỷ bỏ lệnh cũ và xếp lệnh mới ở đuôi hàng đợi).
5. **Để L2 và L3 tách rời thành hai bộ xử lý độc lập dễ trôi lệch trạng thái**:
   - ❌ **Đối mẫu**: Cập nhật một sổ `L2Book` riêng và một bảng `L3` riêng từ hai nhánh mã khác nhau; khi gặp một trường hợp biên như `CancelOrder` vượt khối lượng còn lại hoặc `id` không tồn tại, hai sổ tự cộng trừ lệch nhau và không bao giờ khớp lại được.
   - ✅ **Chuẩn mực**: Đặt `l2: L2Book` làm thành phần con được `L3Book::apply` trực tiếp cập nhật bằng đúng giá trị đã kẹp `actually_cancelled = (*cancel_quantity).min(l.remaining)` và kiểm thử bất biến tổng hợp `L2 ≡ L3` trên hàng nghìn bản tin liên tiếp.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ hàng nghìn dòng mã nguồn thô vào một khối duy nhất, năm thí nghiệm độc lập dưới đây cô lập từng tầng trong đường ống dữ liệu thị trường thành các chương trình Rust 2024 thuần `std` ngắn gọn. Bạn có thể biên dịch và chạy từng thí nghiệm để quan sát trực tiếp từng cơ chế trước khi bước vào kiến trúc hoàn chỉnh của crate `code/ch75/src/main.rs`.

### Thí nghiệm 1: Giao thức Nhị phân Trường Cố định, Big-Endian & Zero-Copy Parsing

Thí nghiệm này dựng một bộ mã hoá và giải mã thu gọn cho bản tin `AddOrder` (42 byte) và `CancelOrder` (29 byte), đối chiếu trực diện kích thước với bản JSON tương ứng, chứng minh bố cục byte big-endian (`b[1..9]`) và kiểm chứng phản ứng từ chối gói tin cắt cụt hoặc sai mã chiều mà không hề cấp phát heap khi giải mã.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side { Buy, Sell }

#[derive(Debug, PartialEq, Eq)]
enum Msg {
    Add { id: u64, sym: u32, side: Side, price: i64, qty: u32 },
    Cancel { id: u64, qty: u32 },
}

#[derive(Debug, PartialEq, Eq)]
struct Packet { seq: u64, ts: u64, msg: Msg }

#[derive(Debug, PartialEq, Eq)]
enum ErrParse { TooShort { needed: usize, got: usize }, BadKind(u8), BadSide(u8) }

fn encode_pkt(p: &Packet) -> Vec<u8> {
    let mut out = Vec::with_capacity(42);
    out.push(match p.msg { Msg::Add { .. } => b'A', Msg::Cancel { .. } => b'X' });
    out.extend_from_slice(&p.seq.to_be_bytes());
    out.extend_from_slice(&p.ts.to_be_bytes());
    match p.msg {
        Msg::Add { id, sym, side, price, qty } => {
            out.extend_from_slice(&id.to_be_bytes());
            out.extend_from_slice(&sym.to_be_bytes());
            out.push(if side == Side::Buy { b'B' } else { b'S' });
            out.extend_from_slice(&price.to_be_bytes());
            out.extend_from_slice(&qty.to_be_bytes());
        }
        Msg::Cancel { id, qty } => {
            out.extend_from_slice(&id.to_be_bytes());
            out.extend_from_slice(&qty.to_be_bytes());
        }
    }
    out
}

fn parse_pkt(b: &[u8]) -> Result<Packet, ErrParse> {
    if b.len() < 17 { return Err(ErrParse::TooShort { needed: 17, got: b.len() }); }
    let kind = b[0];
    let needed = match kind { b'A' => 42, b'X' => 29, _ => 17 };
    if b.len() < needed { return Err(ErrParse::TooShort { needed, got: b.len() }); }
    let u32_at = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap());
    let u64_at = |i: usize| u64::from_be_bytes(b[i..i + 8].try_into().unwrap());
    let i64_at = |i: usize| i64::from_be_bytes(b[i..i + 8].try_into().unwrap());

    let msg = match kind {
        b'A' => Msg::Add {
            id: u64_at(17),
            sym: u32_at(25),
            side: match b[29] { b'B' => Side::Buy, b'S' => Side::Sell, x => return Err(ErrParse::BadSide(x)) },
            price: i64_at(30),
            qty: u32_at(38),
        },
        b'X' => Msg::Cancel { id: u64_at(17), qty: u32_at(25) },
        x => return Err(ErrParse::BadKind(x)),
    };
    Ok(Packet { seq: u64_at(1), ts: u64_at(9), msg })
}

fn main() {
    let p = Packet {
        seq: 0x0102_0304_0506_0708,
        ts: 1_700_000_000_000_000_000,
        msg: Msg::Add { id: 999, sym: 1, side: Side::Buy, price: 8_450, qty: 100 },
    };
    let wire = encode_pkt(&p);
    let json = r#"{"seq":72623859790382856,"ts":1700000000000000000,"type":"add","id":999,"sym":"VNM","side":"B","px":84.50,"qty":100}"#;
    assert_eq!(wire.len(), 42);
    assert_eq!(&wire[1..9], &[1, 2, 3, 4, 5, 6, 7, 8]); // Big-endian MSB trước!
    assert_eq!(parse_pkt(&wire), Ok(p));
    assert_eq!(parse_pkt(&wire[..20]), Err(ErrParse::TooShort { needed: 42, got: 20 }));
    println!("Thí nghiệm 1 OK: nhị phân {} B vs JSON {} B (nhẹ hơn {:.1}x)!", wire.len(), json.len(), json.len() as f64 / wire.len() as f64);
}
```

### Thí nghiệm 2: Máy Trạng Thái `GapDetector` — Chống Bão Phát lại, Gói Trễ & Khe Kép

Thí nghiệm này mô phỏng đầy đủ ba kịch bản khắc nghiệt của mạng UDP multicast: mất hai khe độc lập (`3..=5` và `8`), bản tin trùng lặp từ Feed B, gói `4` đi vòng đến trễ tự đệm âm thầm, rút giữ biên `drain()` không lọt gói tương lai, và tự động thoát chế độ khôi phục khi khe cuối cùng được lấp.

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome { InOrder, Duplicate, Missing(u64, u64), AwaitingRecovery }

struct MiniGap {
    expected: u64,
    highest: Option<u64>,
    pending: Option<(u64, u64)>,
    buf: BTreeMap<u64, String>,
}

impl MiniGap {
    fn new(start: u64) -> Self { Self { expected: start, highest: None, pending: None, buf: BTreeMap::new() } }
    fn receive(&mut self, seq: u64, payload: &str) -> Outcome {
        if seq < self.expected || self.buf.contains_key(&seq) {
            return Outcome::Duplicate;
        }
        let known_until = self.highest.map_or(self.expected, |h| h + 1).max(self.expected);
        self.highest = Some(self.highest.map_or(seq, |h| h.max(seq)));
        self.buf.insert(seq, payload.to_string());
        if seq == self.expected {
            self.advance();
            return Outcome::InOrder;
        }
        if seq <= known_until {
            return Outcome::AwaitingRecovery;
        }
        let (from, to) = (known_until, seq - 1);
        self.pending = Some(match self.pending { Some((f, _)) => (f, to), None => (from, to) });
        Outcome::Missing(from, to)
    }
    fn advance(&mut self) {
        while self.buf.contains_key(&self.expected) { self.expected += 1; }
        if let Some((_, to)) = self.pending && self.expected > to {
            self.pending = None;
        }
    }
    fn fill(&mut self, pkts: Vec<(u64, &str)>) {
        for (s, v) in pkts { if s >= self.expected { self.buf.insert(s, v.to_string()); } }
        self.advance();
    }
    fn drain(&mut self) -> Vec<u64> {
        let mut out = Vec::new();
        while let Some(e) = self.buf.first_entry() {
            if *e.key() >= self.expected { break; }
            out.push(*e.key());
            e.remove();
        }
        out
    }
}

fn main() {
    let mut g = MiniGap::new(0);
    assert_eq!(g.receive(0, "p0"), Outcome::InOrder);
    assert_eq!(g.receive(1, "p1"), Outcome::InOrder);
    assert_eq!(g.receive(2, "p2"), Outcome::InOrder);
    assert_eq!(g.receive(6, "p6"), Outcome::Missing(3, 5)); // Khe 1: xin đúng 1 lần!
    assert_eq!(g.receive(7, "p7"), Outcome::AwaitingRecovery); // Không lặp yêu cầu
    assert_eq!(g.receive(6, "p6_B"), Outcome::Duplicate);    // Lọc bản sao Feed B
    assert_eq!(g.receive(9, "p9"), Outcome::Missing(8, 8));  // Khe 2: phát hiện thêm!
    assert_eq!(g.receive(4, "p4"), Outcome::AwaitingRecovery); // Gói 4 đến trễ tự đệm
    assert_eq!(g.drain(), vec![0, 1, 2]);                    // Dừng đúng trước khe 3!

    g.fill(vec![(3, "p3"), (5, "p5")]);
    assert!(g.pending.is_some()); // Vẫn còn thiếu gói 8
    assert_eq!(g.drain(), vec![3, 4, 5, 6, 7]);
    g.fill(vec![(8, "p8")]);
    assert!(g.pending.is_none()); // Đã khôi phục hoàn toàn!
    assert_eq!(g.drain(), vec![8, 9]);
    println!("Thí nghiệm 2 OK: chặn bão phát lại, chịu gói trễ và tách hai khe chuẩn xác!");
}
```

### Thí nghiệm 3: Sổ Lệnh L2 (`L2Book`) — Khoá Đảo Dấu, Xoá Mức Rỗng, Vi Giá & Phát Hiện Sổ Chéo

Thí nghiệm này kiểm chứng cách `BTreeMap` với khoá đảo dấu `-price` sắp xếp bên mua từ cao xuống thấp, cách xoá mức giá trống ngăn đỉnh sổ trỏ vào hư không, công thức `micro_price()` nghiêng về phía thanh khoản mỏng, và sự khác biệt giữa **sổ khoá** (hợp lệ) với **sổ chéo** (báo động lỗi dữ liệu).

```rust
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side { Buy, Sell }

#[derive(Default)]
struct MiniL2 {
    bids: BTreeMap<i64, (u64, u32)>,
    asks: BTreeMap<i64, (u64, u32)>,
}

impl MiniL2 {
    fn add(&mut self, side: Side, price: i64, qty: u32) {
        let (map, k) = match side { Side::Buy => (&mut self.bids, -price), Side::Sell => (&mut self.asks, price) };
        let e = map.entry(k).or_insert((0, 0));
        e.0 += qty as u64;
        e.1 += 1;
    }
    fn reduce(&mut self, side: Side, price: i64, qty: u32, remove_order: bool) {
        let (map, k) = match side { Side::Buy => (&mut self.bids, -price), Side::Sell => (&mut self.asks, price) };
        if let Some(e) = map.get_mut(&k) {
            e.0 = e.0.saturating_sub(qty as u64);
            if remove_order { e.1 = e.1.saturating_sub(1); }
            if e.0 == 0 { map.remove(&k); } // Tuyệt đối không để lại mức rỗng!
        }
    }
    fn best_bid(&self) -> Option<i64> { self.bids.keys().next().map(|k| -k) }
    fn best_ask(&self) -> Option<i64> { self.asks.keys().next().copied() }
    fn spread(&self) -> Option<i64> { Some(self.best_ask()? - self.best_bid()?) }
    fn micro_price(&self) -> Option<f64> {
        let (kb, (qb, _)) = self.bids.iter().next()?;
        let (ka, (qa, _)) = self.asks.iter().next()?;
        let total = (*qb + *qa) as f64;
        if total == 0.0 { return None; }
        Some(((-*kb) as f64 * *qa as f64 + *ka as f64 * *qb as f64) / total)
    }
}

fn main() {
    let mut l2 = MiniL2::default();
    l2.add(Side::Buy, 8_400, 900);
    l2.add(Side::Buy, 8_390, 200);
    l2.add(Side::Sell, 8_410, 100);
    assert_eq!(l2.spread(), Some(10));
    let mp = l2.micro_price().unwrap();
    assert!((mp - 8_409.0).abs() < 1e-9); // Áp lực mua 900 kéo giá về sát bên bán 8410!

    l2.reduce(Side::Buy, 8_400, 900, true);
    assert_eq!(l2.best_bid(), Some(8_390)); // Đỉnh mua tụt ngay xuống 8390

    let mut crossed = MiniL2::default();
    crossed.add(Side::Buy, 8_500, 100);
    crossed.add(Side::Sell, 8_400, 100);
    assert!(crossed.spread().is_some_and(|s| s < 0)); // Dữ liệu hỏng → phải dừng!
    println!("Thí nghiệm 3 OK: micro_price={:.2}, xoá mức rỗng & phát hiện sổ chéo chuẩn xác!", mp / 100.0);
}
```

### Thí nghiệm 4: Sổ Lệnh L3 (`L3Book`) — Vị trí Hàng đợi, Giữ Chỗ Khi Khớp Một Phần & Mất Chỗ Khi `Replaced`

Thí nghiệm này nối trực tiếp cấu trúc tra cứu mã lệnh `HashMap`, hàng đợi ưu tiên thời gian `BTreeMap<(Side, Price), Vec<OrderId>>` và bản gương `L2` thành một bộ máy nhỏ gọn: kiểm chứng ba lệnh xếp cùng mức giá, chứng minh khớp một phần bảo toàn vị trí đầu hàng trong khi `Replaced` đá lệnh xuống cuối hàng, và đối chiếu bất biến tổng khối lượng giữa `L3` và `L2`.

```rust
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side { Buy, Sell }

struct Order { side: Side, price: i64, rem: u32 }

#[derive(Default)]
struct MiniL3 {
    orders: HashMap<u64, Order>,
    queue: BTreeMap<(Side, i64), Vec<u64>>,
    l2_qty: BTreeMap<(Side, i64), u64>,
}

impl MiniL3 {
    fn add(&mut self, id: u64, side: Side, price: i64, qty: u32) {
        self.orders.insert(id, Order { side, price, rem: qty });
        self.queue.entry((side, price)).or_default().push(id);
        *self.l2_qty.entry((side, price)).or_insert(0) += qty as u64;
    }
    fn fill(&mut self, id: u64, qty: u32) {
        if let Some(o) = self.orders.get_mut(&id) {
            let taken = qty.min(o.rem);
            o.rem -= taken;
            let (s, p, done) = (o.side, o.price, o.rem == 0);
            if let Some(tot) = self.l2_qty.get_mut(&(s, p)) {
                *tot -= taken as u64;
                if *tot == 0 { self.l2_qty.remove(&(s, p)); }
            }
            if done {
                self.orders.remove(&id);
                if let Some(q) = self.queue.get_mut(&(s, p)) {
                    q.retain(|&x| x != id);
                    if q.is_empty() { self.queue.remove(&(s, p)); }
                }
            }
        }
    }
    fn replace(&mut self, old_id: u64, new_id: u64, new_price: i64, new_qty: u32) {
        if let Some(o) = self.orders.get(&old_id).map(|x| (x.side, x.rem)) {
            self.fill(old_id, o.1); // Huỷ sạch lệnh cũ → rút khỏi vị trí cũ!
            self.add(new_id, o.0, new_price, new_qty); // Thêm mới → xuống cuối hàng!
        }
    }
    fn queue_ahead(&self, id: u64) -> Option<u64> {
        let o = self.orders.get(&id)?;
        let q = self.queue.get(&(o.side, o.price))?;
        let pos = q.iter().position(|&x| x == id)?;
        Some(q[..pos].iter().filter_map(|m| self.orders.get(m)).map(|x| x.rem as u64).sum())
    }
}

fn main() {
    let mut b = MiniL3::default();
    b.add(1, Side::Buy, 8_400, 500);
    b.add(2, Side::Buy, 8_400, 300);
    b.add(3, Side::Buy, 8_400, 200);
    b.add(10, Side::Sell, 8_420, 150);
    assert_eq!(b.queue_ahead(3), Some(800));
    assert_eq!(b.queue_ahead(10), Some(0));

    b.fill(1, 200); // Khớp một phần: #1 vẫn đứng đầu (ahead = 0), #3 còn chờ 600
    assert_eq!(b.queue_ahead(1), Some(0));
    assert_eq!(b.queue_ahead(3), Some(600));

    b.replace(1, 4, 8_400, 300); // Đổi lệnh #1 thành #4 → xuống ĐUÔI hàng!
    assert_eq!(b.queue_ahead(2), Some(0));
    assert_eq!(b.queue_ahead(4), Some(500)); // Phải chờ cả #2 (300) và #3 (200)!
    assert_eq!(b.l2_qty.get(&(Side::Buy, 8_400)), Some(&800)); // Bất biến tổng L2 = 300 + 200 + 300!
    assert_eq!(b.l2_qty.get(&(Side::Sell, 8_420)), Some(&150));
    println!("Thí nghiệm 4 OK: bảo toàn chỗ khi khớp một phần & rớt cuối hàng khi Replaced!");
}
```

### Thí nghiệm 5: Đường Ống End-to-End Tất Định (Sinh Phiên → Rớt Gói → Khôi Phục → Kiểm Chứng Bất Biến)

Thí nghiệm cuối cùng kết nối toàn bộ chuỗi giá trị của chương trên một dòng dữ liệu mô phỏng tất định bằng bộ sinh đồng dư tuyến tính (**LCG**) với hạt giống cố định: mã hoá từng gói thành byte big-endian trên dây, giả lập rơi gói trên mạng UDP, giải mã lại, chạy qua khâu phát hiện khe và khôi phục, rồi dựng sổ L2 kiểm chứng tính lành mạnh của đường ống.

```rust
use std::collections::BTreeMap;

fn lcg_next(state: &mut u64) -> u64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *state
}

fn main() {
    let mut seed = 42u64;
    let mut raw_packets: Vec<Vec<u8>> = Vec::with_capacity(12);
    for seq in 0u64..12 {
        let r = lcg_next(&mut seed);
        let is_buy = ((r >> 40) % 2) == 0;
        let offset = ((r >> 44) % 10) as i64;
        let price = if is_buy { 8_400 - 1 - offset } else { 8_400 + 1 + offset };
        let qty = 100 + (((r >> 48) % 5) as u32) * 100;

        let mut buf = Vec::with_capacity(22);
        buf.extend_from_slice(&seq.to_be_bytes());
        buf.push(if is_buy { b'B' } else { b'S' });
        buf.extend_from_slice(&price.to_be_bytes());
        buf.extend_from_slice(&qty.to_be_bytes());
        raw_packets.push(buf);
    }

    // Giả lập nhận qua UDP mất gói 4 và 5, rồi phát lại bổ sung và sắp xếp theo seq
    let mut rx_buf: BTreeMap<u64, (u8, i64, u32)> = BTreeMap::new();
    let mut missing = Vec::new();
    let mut expected = 0u64;
    for (idx, pkt) in raw_packets.iter().enumerate() {
        if idx == 4 || idx == 5 { continue; }
        let seq = u64::from_be_bytes(pkt[0..8].try_into().unwrap());
        let side = pkt[8];
        let price = i64::from_be_bytes(pkt[9..17].try_into().unwrap());
        let qty = u32::from_be_bytes(pkt[17..21].try_into().unwrap());
        rx_buf.insert(seq, (side, price, qty));
        if seq > expected && missing.is_empty() {
            missing.extend(expected..seq);
        }
        while rx_buf.contains_key(&expected) { expected += 1; }
    }
    assert_eq!(missing, vec![4, 5]);
    for m in missing {
        let pkt = &raw_packets[m as usize];
        rx_buf.insert(m, (pkt[8], i64::from_be_bytes(pkt[9..17].try_into().unwrap()), u32::from_be_bytes(pkt[17..21].try_into().unwrap())));
    }

    let (mut best_bid, mut best_ask) = (i64::MIN, i64::MAX);
    for (side, price, _) in rx_buf.values() {
        if *side == b'B' { best_bid = best_bid.max(*price); } else { best_ask = best_ask.min(*price); }
    }
    assert!(best_bid < best_ask);
    println!("Thí nghiệm 5 OK: xử lý trọn {} gói tất định, khôi phục 2 gói rơi, sổ sạch bid={} < ask={}!", rx_buf.len(), best_bid, best_ask);
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch75/src/main.rs](./code/ch75/src/main.rs))**: Triển khai đầy đủ cả năm tầng hệ thống trên mô hình dữ liệu thực chiến (`FeedPacket`, `Message`, `ParseError`, `analyze`, `encode`, `SeqOutcome`, `GapDetector`, `PriceLevel`, `L2Book`, `L3Order`, `L3Book`, `generate_session`) với `#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, không `#[allow(dead_code)]`, tương thích hoàn toàn với `wasm32-wasip1`, kèm **`36` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch75` và `cargo test -p ch75` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch75` & Bất biến Kỹ thuật

Để người đọc dễ nắm bắt bức tranh toàn cảnh trước khi mở mã nguồn đầy đủ [code/ch75/src/main.rs](./code/ch75/src/main.rs) (hơn `1.480` dòng kể cả tài liệu và bộ kiểm thử), dưới đây là cấu trúc 5 khu vực thiết kế và các bất biến cốt lõi được bảo vệ bởi `36` unit tests:

1. **Khu vực 1 — Giao thức nhị phân kiểu ITCH (`Price`, `Quantity`, `OrderId`, `Side`, `Message`, `FeedPacket`, `ParseError`, `analyze`, `encode`)**:
   - Đóng gói `4` loại sự kiện sổ lệnh cốt lõi (`AddOrder`, `CancelOrder`, `Fill`, `Replaced`) với bảng lỗi cấu trúc `ParseError::{TooShort, UnknownMessageKind, UnknownSide}`.
   - Hàm `analyze` giải mã không cấp phát từ `&[u8]`, còn hàm `encode` đóng gói đối xứng phục vụ sinh dữ liệu kiểm thử và ghi phiên liên thông sang [Chương 76](./chuong_76.md).
   - Được canh gác bởi **`6` unit tests**: kiểm thử khép kín mã hoá/giải mã cho mọi biến thể (bao gồm giá âm), từ chối gói ngắn hơn `17` byte và thiếu thân, từ chối mã loại lạ (`b'Z'`), từ chối mã chiều lạ (`b'?'`), kiểm chứng tỷ lệ nén nhị phân `42` byte so với JSON, và xác nhận thứ tự byte big-endian.
2. **Khu vực 2 — Máy trạng thái Phát hiện Khe (`SeqOutcome`, `GapDetector`)**:
   - Điều phối bốn trạng thái trả về `InOrder`, `Duplicate`, `MissingMessages { from, to, count }`, và `AwaitingRecovery` qua `receive`, `advance`, `drain`, `fill_gap`, `is_recovering`, và `buffered_len`.
   - Được canh gác bởi **`11` unit tests**: kiểm chứng luồng liền mạch không khe, phát hiện khe chính xác số lượng mất, **cam kết chỉ xin phát lại đúng một lần cho mỗi khe**, thoát chế độ khôi phục sau khi đủ gói, loại bỏ bản sao từ Feed B (kể cả bản sao của gói đang nằm đệm), đệm gói đến sớm, rút sạch theo thứ tự sau khi lấp khe, tự động lấp khe khi gói trễ về, dừng `drain()` đúng trước khe đầu tiên, và phát hiện thêm khe thứ hai nằm sau khe thứ nhất.
3. **Khu vực 3 — Sổ lệnh Tổng hợp L2 (`PriceLevel`, `L2Book`)**:
   - Lưu `bids` bằng khoá đảo dấu `-price` và `asks` bằng `+price` trong `BTreeMap<Price, (u64, u32)>`, phơi bày `add`, `reduce`, `best_bid`, `best_ask`, `spread`, `num_levels`, `qty_at`, `top_levels`, `micro_price`, cùng ba hàm kiểm tra sức khoẻ `is_locked`, `is_crossed`, `is_healthy`.
   - Được canh gác bởi **`8` unit tests**: giá tốt nhất hai chiều, gộp khối lượng và đếm số lệnh theo mức, **xoá sạch mức rỗng khỏi sổ**, kẹp trừ quá mức không tràn âm (`saturating_sub`), sổ rỗng không hoảng loạn, phân biệt rạch ròi sổ khoá hợp lệ với sổ chéo hỏng dữ liệu, vi giá lệch về phía thanh khoản mỏng, và thứ tự ưu tiên giá ở `top_levels`.
4. **Khu vực 4 — Sổ lệnh Từng Lệnh L3 (`L3Order`, `L3Book`)**:
   - Giữ ba cấu trúc đồng bộ `orders` (`HashMap`), `queue` (`BTreeMap<(Side, Price), Vec<OrderId>>`), và `l2` (`L2Book`), thực thi đủ bốn phép biến đổi của `apply(&Message)` và truy vấn `queue_position`, `queue_ahead`, `open_orders`.
   - Được canh gác bởi **`8` unit tests**: kiểm chứng **bất biến tổng hợp L2 ≡ L3 xuyên suốt phiên `3.000` thông điệp**, thứ tự ưu tiên thời gian FIFO, lệnh đầu khớp hết đẩy cả hàng tiến lên, khớp một phần giữ nguyên chỗ, `Replaced` đẩy xuống cuối hàng, huỷ mã lạ giữ nguyên sổ, huỷ vượt khối lượng còn lại an toàn, và trả `None` cho mã không tồn tại.
5. **Khu vực 5 — Bộ sinh Phiên Tất Định (`generate_session`) & Chương trình Minh hoạ (`main`)**:
   - Dùng bộ sinh số giả ngẫu nhiên LCG `64` bit tạo ra luồng bản tin hợp lệ không bao giờ tự chéo sổ (bên mua đặt dưới `8_400`, bên bán đặt trên `8_400`), có huỷ và khớp một phần trên các lệnh đang sống, cùng dấu thời gian tăng nghiêm ngặt phục vụ làm nền tảng cho bộ phát lại của [Chương 76](./chuong_76.md).
   - Được canh gác bởi **`3` unit tests**: cùng hạt giống sinh dữ liệu giống hệt từng bit và không khe, dấu thời gian đơn điệu tăng nghiêm ngặt, và toàn bộ `500` bản tin sinh ra đều mã hoá–giải mã khép kín.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi chuyển sang Rust 2024 để viết tầng giải mã nhị phân không cấp phát và các cấu trúc sổ lệnh dùng `BTreeMap`/`HashMap`, bộ kiểm tra kiểu và trình kiểm tra mượn (*Borrow Checker*) chặn đứng ngay lúc biên dịch những lỗi quản lý bộ nhớ và đọc lát cắt từng dễ gây tai hoạ ở C/C++:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân trong đường ống dữ liệu thị trường | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0308** | ``expected `[u8; 8]`, found `[u8]` `` | Truyền thẳng lát cắt độ dài động `&b[1..9]` (hay `b[1..9]`) vào `u64::from_be_bytes`, vốn đòi hỏi mảng kích thước tĩnh `[u8; 8]`. | Kiểm tra tổng độ dài trước rồi gọi `b[1..9].try_into().unwrap()` hoặc truyền lỗi `TryFromSliceError` bằng `.try_into().map_err(...)?`. |
| **E0502** | ``cannot borrow `*bids` as mutable because it is also borrowed as immutable`` | Cố lặp qua `bids.iter()` để dọn các mức giá có khối lượng `0` rồi gọi `bids.remove(&price)` ngay bên trong thân vòng lặp. | Xoá ngay tại điểm trừ về `0` (như `L2Book::reduce`), hoặc dùng `retain`, hoặc thu thập khoá cần xoá vào `Vec` trước rồi mới lặp xoá sau. |
| **E0507** | ``cannot move out of index of `BTreeMap<(Side, i64), Vec<u64>>` `` | Viết `let q = queue[&(side, price)];` để lấy hàng đợi `Vec<OrderId>` ra khỏi `BTreeMap` bằng phép lập chỉ mục không `Copy`. | Mượn tham chiếu `&queue[&key]` / `queue.get(&key)` để đọc vị trí, hoặc gọi `queue.remove(&key)` nếu thực sự cần chuyển quyền sở hữu. |
| **E0382** | `use of moved value: pkt` | Đưa giá trị `FeedPacket` (không cài `Copy` hoặc chứa dữ liệu sở hữu) truyền theo giá trị vào `GapDetector`, rồi lại đem `pkt` đi ghi log hay gửi vào đường ống phụ. | Truyền tham chiếu `&FeedPacket` cho khâu đọc/ghi log, hoặc cài `Clone` và `.clone()` có chủ đích khi cần nhân bản vào bộ đệm. |
| **E0596** | `cannot borrow book as mutable, as it is not declared as mutable` | Khai báo `let book = L3Book::new();` bất biến rồi gọi `book.apply(&msg)` hoặc `book.l2.reduce(...)`. | Khai báo `let mut book = L3Book::new();` tại điểm sở hữu sổ lệnh đang tiến hoá theo dòng bản tin. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch đoạn mã tổng hợp ba lỗi thường gặp nhất trong bài toán phân tích gói tin nhị phân và quản lý hàng đợi sổ lệnh bằng `rustc --edition 2024`, trình biên dịch chỉ đích danh từng vi phạm ngay từ lúc biên dịch mà chưa cần chạy một dòng thử nghiệm nào:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::BTreeMap;

fn parse_seq(buf: &[u8]) -> u64 {
    u64::from_be_bytes(buf[1..9])
}

fn prune_empty_levels(bids: &mut BTreeMap<i64, u64>) {
    for (&price, &qty) in bids.iter() {
        if qty == 0 {
            bids.remove(&price);
        }
    }
}

fn take_queue(queue: &BTreeMap<i64, Vec<u64>>, price: i64) -> Vec<u64> {
    queue[&price]
}

fn main() {
    let _ = parse_seq(&[0u8; 16]);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024` cho nhóm lỗi chuyển đổi lát cắt (`E0308`), xung đột mượn kép (`E0502`) và lấy quyền sở hữu qua chỉ mục (`E0507`):

```text
error[E0308]: mismatched types
 --> src/main.rs:4:24
  |
4 |     u64::from_be_bytes(buf[1..9])
  |     ------------------ ^^^^^^^^^ expected `[u8; 8]`, found `[u8]`
  |     |
  |     arguments to this function are incorrect
  |
note: associated function defined here
 --> library/core/src/num/uint_macros.rs:4109:22
  |
  |     pub const fn from_be_bytes(bytes: [u8; size_of::<Self>()]) -> ...
  |                  ^^^^^^^^^^^^^

error[E0502]: cannot borrow `*bids` as mutable because it is also borrowed as immutable
  --> src/main.rs:10:13
   |
 8 |     for (&price, &qty) in bids.iter() {
   |                           -----------
   |                           |
   |                           immutable borrow occurs here
   |                           immutable borrow later used here
 9 |         if qty == 0 {
10 |             bids.remove(&price);
   |             ^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
11 |         }
12 |     }
   |
   = help: consider using an index-based loop instead, or collecting modifications into a separate collection

error[E0507]: cannot move out of index of `BTreeMap<i64, Vec<u64>>`
  --> src/main.rs:16:5
   |
16 |     queue[&price]
   |     ^^^^^^^^^^^^^ move occurs because value has type `Vec<u64>`, which does not implement the `Copy` trait
   |
help: you can `clone` the value and consume it, but this might not be your desired behavior
   |
16 |     <Vec<u64> as Clone>::clone(&queue[&price])
   |     ++++++++++++++++++++++++++++             +
```

Nhìn vào hai gợi ý `= help:` của trình biên dịch: ở `E0502`, thay vòng lặp `for ... { bids.remove(...); }` bằng phương thức `bids.retain(|_, qty| *qty > 0)` (hoặc xoá trực tiếp tại điểm giảm khối lượng trong `L2Book::reduce`) vừa sạch hơn vừa tránh hẳn một phép cấp phát vector tạm; ở `E0507`, nếu hàm chỉ cần tìm vị trí hoặc tổng khối lượng đứng trước, bạn trả tham chiếu `&[u64]` hoặc gọi `queue.get(&price)` để đọc tại chỗ mà không hề nhân bản `Vec` trên heap!

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 Điểm cốt lõi cần ghi nhớ

1. **Giao thức nhị phân trường cố định là điều kiện tiên quyết cho tốc độ**: Giải mã từ các độ lệch cố định bằng `from_be_bytes` sau hai bước kiểm biên loại bỏ hoàn toàn phân tích dấu ngoặc, cấp phát heap và sai số dấu phẩy động của `f64`, đưa giá về số nguyên `i64` theo tick nhất quán.
2. **Mạng multicast UDP buộc máy thu phải có trạng thái khôi phục có trí nhớ**: `GapDetector` kết hợp `expected_seq`, `highest_seen`, `known_until` và `pending_gap` để vừa xin phát lại **đúng một lần** cho từng khe mới, vừa đệm các bản tin tương lai mà không làm tắc trạm khôi phục của sàn.
3. **`BTreeMap` mang lại thứ tự giá tự nhiên và tính tất định bit-for-bit**: Khoá đảo dấu `-price` cho bên mua giúp đỉnh sổ luôn nằm ở phần tử đầu tiên, xoá sạch mức rỗng ngăn chặn đỉnh giá ma, và thứ tự duyệt tất định giúp toàn bộ phiên có thể ghi–phát lại tái lập nguyên vẹn ở [Chương 76](./chuong_76.md).
4. **Sổ L3 bảo vệ chiến lược tạo lập khỏi chọn lọc bất lợi**: Duy trì đồng bộ ba chỉ mục (`orders`, `queue`, `l2`) cho biết chính xác vị trí và khối lượng đứng trước lệnh của bạn; giảm khối lượng giữ nguyên chỗ trong hàng, trong khi `Replaced` đá lệnh xuống cuối hàng.
5. **Kiểm tra sức khoẻ sổ là cầu dao tối thượng**: Sổ khoá (`spread == 0`) có thể hợp lệ trong tình huống đặc thù, nhưng sổ chéo (`spread < 0`, `best_bid > best_ask`) luôn báo hiệu hỏng dữ liệu hoặc mất gói — buộc đường ống dừng ngay lập tức thay vì tưởng nhầm là cơ hội chênh lệch giá.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Đối chiếu & Phục hồi Ảnh chụp Sổ lệnh L2 `reconcile` / `rebuild_from`)**:
   Sử dụng `L2Book`, `Price`, `Side` và `BTreeMap` của crate `ch75`:
   - Định nghĩa `pub enum ReconcileOutcome { Match, Mismatch { levels: usize, details: Vec<String> } }` cài đặt `#[derive(Debug, PartialEq, Eq)]`.
   - Bổ sung cho `L2Book` ba phương thức: `pub fn levels(&self, side: Side) -> &BTreeMap<Price, (u64, u32)>`, `pub fn reconcile(&self, snap: &L2Book) -> ReconcileOutcome` (so sánh từng mức giá hai chiều — báo rõ sai lệch khối lượng/số lệnh hoặc thiếu ở một trong hai sổ theo giá thật đã khử dấu âm bên mua), và `pub fn rebuild_from(&mut self, snap: &L2Book)` (xây lại toàn phần từ ảnh chụp thay vì cố vá).
   - Viết `#[test]` và `fn main()` chứng minh khi sổ gia tăng bị trôi lệch một mức mua và thừa một mức bán, `reconcile` trả về `Mismatch { levels: 2, .. }` và sau `rebuild_from`, `reconcile` lập tức trở về `Match`.

2. **Bài tập 2 (Trung bình — Bộ theo dõi Vị trí Xếp hàng `QueueTracker` trên Luồng L3)**:
   Sử dụng `L3Book`, `Message`, `OrderId`, `Price` và `Side` của crate `ch75`:
   - Xây dựng `pub struct QueueTracker { pub our_order_id: OrderId, pub price: Price, pub queue_ahead: u64, pub initial_queue_ahead: u64 }`.
   - Cài đặt `new(book: &L3Book, id: OrderId) -> Option<Self>`, `on_ahead_reduced(&mut self, quantity: u64)` (trừ bão hoà khi lệnh đứng trước khớp hoặc huỷ), `sync_from_book(&mut self, book: &L3Book) -> Option<u64>` (đồng bộ lại chính xác `queue_ahead` trực tiếp từ `L3Book`, trả `None` nếu lệnh đã rời sổ), `progress(&self) -> f64` (`0.0..=1.0`), và `fill_probability(&self, expected_volume: u64) -> f64`.
   - Viết `#[test]` và `fn main()` mô phỏng chuỗi sự kiện: lệnh của mình xếp thứ 3 sau `800` đơn vị, một lệnh đứng trước bị huỷ một phần `300`, một lệnh mới `900` xếp **sau** ta không làm tăng `queue_ahead`, và xác minh `progress()` phản ánh chính xác tiến độ tiến lên đầu hàng.

3. **Bài tập 3 (Nâng cao — Đường ống Hợp nhất `MarketDataPipeline` kèm Cầu dao Sổ Chéo)**:
   Sử dụng `GapDetector`, `L3Book`, `FeedPacket`, `SeqOutcome`, `Price` của crate `ch75`:
   - Định nghĩa `pub enum PipelineEvent { Applied { packets: usize, best_bid: Option<Price>, best_ask: Option<Price> }, GapDetected { from: u64, to: u64, count: u64 }, BufferedRecovery, DuplicateSkipped, HaltedCrossedBook { bid: Price, ask: Price } }` cài đặt `#[derive(Debug, Clone, PartialEq, Eq)]`.
   - Xây dựng `pub struct MarketDataPipeline` chứa `detector: GapDetector`, `book: L3Book`, `halted: bool`, `applied_count: usize`, cài đặt `new(start_seq: u64) -> Self`, `ingest(&mut self, packet: FeedPacket) -> PipelineEvent`, `recover(&mut self, packets: Vec<FeedPacket>) -> PipelineEvent`, và các hàm đọc trạng thái `is_halted(&self) -> bool`, `applied_count(&self) -> usize`, `book(&self) -> &L3Book`.
   - Yêu cầu bất biến: khi nhận gói làm sổ bị chéo (`book.l2.is_crossed()`), `MarketDataPipeline` phải lập tức bật cờ `halted = true`, trả `HaltedCrossedBook { bid, ask }`, và từ chối áp dụng mọi bản tin hoặc gói khôi phục về sau. Viết `#[test]` và `fn main()` kiểm chứng cả hai luồng: (a) khôi phục khe sạch sẽ qua `recover` và giữ đồng bộ L2/L3; (b) gặp gói gây chéo sổ là ngắt mạch vĩnh viễn.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `self.levels(side)` để duyệt hai chiều cặp `(ours, theirs)` qua `Side::Buy` và `Side::Sell`. Khi định dạng thông báo chênh lệch, nhớ chuyển khoá của bên mua từ `-price` về giá dương ban đầu (`let price = if side == Side::Buy { -*key } else { *key };`) để người vận hành đọc được mức giá thật thay vì số âm nội bộ. Ở `rebuild_from`, gán trực tiếp `self.bids = snap.bids.clone()` và `self.asks = snap.asks.clone()` để thay thế toàn trạng thái.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, PartialEq, Eq)]
pub enum ReconcileOutcome {
    Match,
    Mismatch { levels: usize, details: Vec<String> },
}

impl L2Book {
    /// Trả tham chiếu bất biến tới bản đồ mức giá nội bộ một phía của sổ.
    /// Lưu ý: khoá của bên mua (`Side::Buy`) được lưu ở dạng đảo dấu `-price`.
    pub fn levels(&self, side: Side) -> &BTreeMap<Price, (u64, u32)> {
        match side {
            Side::Buy => &self.bids,
            Side::Sell => &self.asks,
        }
    }

    pub fn reconcile(&self, snap: &L2Book) -> ReconcileOutcome {
        let mut details = Vec::new();
        for side in [Side::Buy, Side::Sell] {
            let (ours, theirs) = (self.levels(side), snap.levels(side));
            for (key, level) in ours {
                let price = if side == Side::Buy { -*key } else { *key };
                match theirs.get(key) {
                    Some(t) if t == level => {}
                    Some(t) => details.push(format!(
                        "{side:?} {price}: của ta={level:?}, ảnh chụp={t:?}"
                    )),
                    None => details.push(format!(
                        "{side:?} {price}: của ta={level:?}, ảnh chụp=THIẾU"
                    )),
                }
            }
            for key in theirs.keys() {
                if !ours.contains_key(key) {
                    let price = if side == Side::Buy { -*key } else { *key };
                    details.push(format!("{side:?} {price}: của ta=THIẾU"));
                }
            }
        }
        if details.is_empty() {
            ReconcileOutcome::Match
        } else {
            ReconcileOutcome::Mismatch {
                levels: details.len(),
                details,
            }
        }
    }

    /// Khi phát hiện lệch sổ: xây lại toàn phần từ ảnh chụp, tuyệt đối không vá tay.
    pub fn rebuild_from(&mut self, snap: &L2Book) {
        self.bids = snap.bids.clone();
        self.asks = snap.asks.clone();
    }
}

#[test]
fn exercise_1_reconcile_detects_drift_and_rebuilds_cleanly() {
    let mut local = L2Book::new();
    local.add(Side::Buy, 8_400, 100);
    local.add(Side::Sell, 8_420, 200); // Mức bán dư do mất bản tin huỷ

    let mut snapshot = L2Book::new();
    snapshot.add(Side::Buy, 8_400, 300); // Khối lượng lệch (100 vs 300)
    snapshot.add(Side::Sell, 8_410, 150); // Mức bán mới bị thiếu ở bản cục bộ

    match local.reconcile(&snapshot) {
        ReconcileOutcome::Mismatch { levels, details } => {
            assert_eq!(levels, 3);
            assert_eq!(details.len(), 3);
        }
        ReconcileOutcome::Match => panic!("lệch sổ bắt buộc phải bị phát hiện"),
    }

    local.rebuild_from(&snapshot);
    assert_eq!(local.reconcile(&snapshot), ReconcileOutcome::Match);
    assert_eq!(local.best_bid(), Some(8_400));
    assert_eq!(local.best_ask(), Some(8_410));
}

fn main() {
    let mut local = L2Book::new();
    local.add(Side::Buy, 8_400, 100);
    let mut snap = L2Book::new();
    snap.add(Side::Buy, 8_400, 250);
    snap.add(Side::Sell, 8_410, 100);

    println!("Trước phục hồi: {:?}", local.reconcile(&snap));
    local.rebuild_from(&snap);
    assert_eq!(local.reconcile(&snap), ReconcileOutcome::Match);
    println!("Bài tập 1 hoàn tất: đối chiếu khớp toàn vẹn sau rebuild_from!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

`L3Book::queue_ahead(id)` đã tính sẵn tổng khối lượng còn lại của tất cả lệnh nằm trước `id` trên lát cắt `h[..pos]`. Khi tạo `QueueTracker::new(book, id)`, bạn chụp lại giá trị ban đầu vào cả `initial_queue_ahead` lẫn `queue_ahead`. Phương thức `sync_from_book` gọi lại `book.queue_ahead(self.our_order_id)` để cập nhật `self.queue_ahead` theo trạng thái hiện hành của sổ L3 và trả `None` nếu lệnh đã khớp hết hoặc bị huỷ.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct QueueTracker {
    pub our_order_id: OrderId,
    pub price: Price,
    pub queue_ahead: u64,
    pub initial_queue_ahead: u64,
}

impl QueueTracker {
    pub fn new(book: &L3Book, id: OrderId) -> Option<Self> {
        let order = book.orders.get(&id)?;
        let ahead = book.queue_ahead(id)?;
        Some(QueueTracker {
            our_order_id: id,
            price: order.price,
            queue_ahead: ahead,
            initial_queue_ahead: ahead,
        })
    }

    /// Cập nhật nhanh khi biết chắc một phần lệnh đứng trước bị khớp hoặc huỷ.
    pub fn on_ahead_reduced(&mut self, quantity: u64) {
        self.queue_ahead = self.queue_ahead.saturating_sub(quantity);
    }

    /// Đồng bộ trực tiếp với sổ L3; trả `None` nếu lệnh của mình không còn trên sổ.
    pub fn sync_from_book(&mut self, book: &L3Book) -> Option<u64> {
        let ahead = book.queue_ahead(self.our_order_id)?;
        self.queue_ahead = ahead;
        Some(ahead)
    }

    pub fn progress(&self) -> f64 {
        if self.initial_queue_ahead == 0 {
            return 1.0;
        }
        1.0 - (self.queue_ahead as f64 / self.initial_queue_ahead as f64)
    }

    pub fn fill_probability(&self, expected_volume: u64) -> f64 {
        if self.queue_ahead == 0 {
            return 1.0;
        }
        (expected_volume as f64 / self.queue_ahead as f64).min(1.0)
    }
}

#[test]
fn exercise_2_queue_tracker_ignores_orders_behind_and_tracks_progress() {
    let mut book = L3Book::new();
    for (id, qty) in [(1u64, 500u32), (2, 300), (3, 200)] {
        book.apply(&Message::AddOrder {
            id,
            symbol_id: 1,
            side: Side::Buy,
            price: 8_400,
            quantity: qty,
        });
    }

    let mut tracker = QueueTracker::new(&book, 3).unwrap();
    assert_eq!(tracker.price, 8_400);
    assert_eq!(tracker.initial_queue_ahead, 800);
    assert_eq!(tracker.progress(), 0.0);

    // Kiểm tra cập nhật tăng dần trực tiếp khi có lệnh đứng trước vừa huỷ bớt
    tracker.on_ahead_reduced(100);
    assert_eq!(tracker.queue_ahead, 700);
    assert_eq!(tracker.sync_from_book(&book), Some(800));

    // Lệnh mới #4 xếp sau ta không làm tăng `queue_ahead`
    book.apply(&Message::AddOrder {
        id: 4,
        symbol_id: 1,
        side: Side::Buy,
        price: 8_400,
        quantity: 900,
    });
    assert_eq!(tracker.sync_from_book(&book), Some(800));

    // Lệnh #1 đứng trước bị huỷ 300, rồi #2 bị khớp 300
    book.apply(&Message::CancelOrder {
        id: 1,
        cancel_quantity: 300,
    });
    book.apply(&Message::Fill {
        id: 2,
        quantity: 300,
        price: 8_400,
    });
    assert_eq!(tracker.sync_from_book(&book), Some(200));
    assert!((tracker.progress() - 0.75).abs() < 1e-9);
    assert!((tracker.fill_probability(100) - 0.5).abs() < 1e-9);

    // Nếu lệnh #3 tự gửi Replaced → rời vị trí cũ và xuống cuối hàng (sau #4!)
    book.apply(&Message::Replaced {
        old_id: 3,
        new_id: 5,
        price: 8_400,
        quantity: 200,
    });
    assert_eq!(tracker.sync_from_book(&book), None);
    let after_replace = QueueTracker::new(&book, 5).unwrap();
    assert_eq!(after_replace.queue_ahead, 1_100);
}

fn main() {
    let mut book = L3Book::new();
    book.apply(&Message::AddOrder {
        id: 10,
        symbol_id: 1,
        side: Side::Buy,
        price: 8_400,
        quantity: 400,
    });
    book.apply(&Message::AddOrder {
        id: 11,
        symbol_id: 1,
        side: Side::Buy,
        price: 8_400,
        quantity: 100,
    });
    let mut tracker = QueueTracker::new(&book, 11).unwrap();
    book.apply(&Message::Fill {
        id: 10,
        quantity: 200,
        price: 8_400,
    });
    tracker.sync_from_book(&book);
    println!(
        "Bài tập 2 hoàn tất: tiến độ={:.0}%, xác suất khớp (với vol 200)={:.0}%",
        tracker.progress() * 100.0,
        tracker.fill_probability(200) * 100.0
    );
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Hãy tách một phương thức nội bộ `fn drain_and_apply(&mut self) -> PipelineEvent` thực hiện vòng lặp qua `self.detector.drain()`: sau mỗi `self.book.apply(&pkt.message)`, tăng `self.applied_count += 1` và kiểm tra ngay `if self.book.l2.is_crossed()`. Ngay khi phát hiện sổ chéo, đặt `self.halted = true` và trả về `PipelineEvent::HaltedCrossedBook { bid, ask }` ngay lập tức — không áp dụng thêm bản tin nào phía sau nữa.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineEvent {
    Applied {
        packets: usize,
        best_bid: Option<Price>,
        best_ask: Option<Price>,
    },
    GapDetected {
        from: u64,
        to: u64,
        count: u64,
    },
    BufferedRecovery,
    DuplicateSkipped,
    HaltedCrossedBook {
        bid: Price,
        ask: Price,
    },
}

pub struct MarketDataPipeline {
    detector: GapDetector,
    book: L3Book,
    halted: bool,
    applied_count: usize,
}

impl MarketDataPipeline {
    pub fn new(start_seq: u64) -> Self {
        Self {
            detector: GapDetector::new(start_seq),
            book: L3Book::new(),
            halted: false,
            applied_count: 0,
        }
    }

    pub fn is_halted(&self) -> bool {
        self.halted
    }

    pub fn applied_count(&self) -> usize {
        self.applied_count
    }

    pub fn book(&self) -> &L3Book {
        &self.book
    }

    fn current_crossed_event(&self) -> Option<PipelineEvent> {
        if self.book.l2.is_crossed() {
            Some(PipelineEvent::HaltedCrossedBook {
                bid: self.book.l2.best_bid().unwrap_or(0),
                ask: self.book.l2.best_ask().unwrap_or(0),
            })
        } else {
            None
        }
    }

    fn drain_and_apply(&mut self) -> PipelineEvent {
        let ready = self.detector.drain();
        let count = ready.len();
        for pkt in ready {
            self.book.apply(&pkt.message);
            self.applied_count += 1;
            if let Some(ev) = self.current_crossed_event() {
                self.halted = true;
                return ev;
            }
        }
        PipelineEvent::Applied {
            packets: count,
            best_bid: self.book.l2.best_bid(),
            best_ask: self.book.l2.best_ask(),
        }
    }

    pub fn ingest(&mut self, packet: FeedPacket) -> PipelineEvent {
        if self.halted {
            return self
                .current_crossed_event()
                .unwrap_or(PipelineEvent::HaltedCrossedBook { bid: 0, ask: 0 });
        }
        match self.detector.receive(packet) {
            SeqOutcome::InOrder => self.drain_and_apply(),
            SeqOutcome::Duplicate => PipelineEvent::DuplicateSkipped,
            SeqOutcome::MissingMessages { from, to, count } => {
                PipelineEvent::GapDetected { from, to, count }
            }
            SeqOutcome::AwaitingRecovery => PipelineEvent::BufferedRecovery,
        }
    }

    pub fn recover(&mut self, packets: Vec<FeedPacket>) -> PipelineEvent {
        if self.halted {
            return self
                .current_crossed_event()
                .unwrap_or(PipelineEvent::HaltedCrossedBook { bid: 0, ask: 0 });
        }
        self.detector.fill_gap(packets);
        self.drain_and_apply()
    }
}

#[test]
fn exercise_3_pipeline_recovers_gaps_and_halts_on_crossed_book() {
    let session = generate_session(15, 21);
    let mut pipe = MarketDataPipeline::new(0);

    for (i, pkt) in session.iter().enumerate() {
        if i == 4 || i == 5 {
            continue;
        }
        let ev = pipe.ingest(pkt.clone());
        if i == 6 {
            assert_eq!(
                ev,
                PipelineEvent::GapDetected {
                    from: 4,
                    to: 5,
                    count: 2
                }
            );
        } else if i > 6 {
            assert_eq!(ev, PipelineEvent::BufferedRecovery);
        }
    }
    assert_eq!(pipe.applied_count(), 4);

    let after = pipe.recover(vec![session[4].clone(), session[5].clone()]);
    assert!(matches!(after, PipelineEvent::Applied { packets: 11, .. }));
    assert_eq!(pipe.applied_count(), 15);
    assert!(pipe.book().open_orders() > 0);
    assert!(pipe.book().l2.is_healthy());
    assert!(!pipe.is_halted());

    // Bơm một cặp bản tin tạo sổ chéo (mua 9000 vượt lên trên giá bán tốt nhất hiện hữu) → phải ngắt mạch!
    let _ = pipe.ingest(FeedPacket {
        seq: 15,
        timestamp_nanos: 9_000_000_000,
        message: Message::AddOrder {
            id: 99_001,
            symbol_id: 1,
            side: Side::Sell,
            price: 8_500,
            quantity: 100,
        },
    });
    let expected_ask = pipe.book().l2.best_ask().unwrap();
    let halt_ev = pipe.ingest(FeedPacket {
        seq: 16,
        timestamp_nanos: 9_000_001_000,
        message: Message::AddOrder {
            id: 99_002,
            symbol_id: 1,
            side: Side::Buy,
            price: 9_000,
            quantity: 100,
        },
    });
    assert_eq!(
        halt_ev,
        PipelineEvent::HaltedCrossedBook {
            bid: 9_000,
            ask: expected_ask
        }
    );
    assert!(pipe.is_halted());

    // Mọi bản tin tiếp theo đều bị cầu dao chặn lại
    let blocked = pipe.ingest(FeedPacket {
        seq: 17,
        timestamp_nanos: 9_000_002_000,
        message: Message::CancelOrder {
            id: 99_002,
            cancel_quantity: 100,
        },
    });
    assert!(matches!(blocked, PipelineEvent::HaltedCrossedBook { .. }));
    assert_eq!(pipe.applied_count(), 17);
}

fn main() {
    let session = generate_session(10, 7);
    let mut pipe = MarketDataPipeline::new(0);
    for (i, pkt) in session.iter().enumerate() {
        if i == 3 || i == 4 {
            continue;
        }
        let _ = pipe.ingest(pkt.clone());
    }
    let ev = pipe.recover(vec![session[3].clone(), session[4].clone()]);
    println!(
        "Bài tập 3 hoàn tất: {:?}, tổng bản tin sạch đã áp dụng={}, open_orders={}",
        ev,
        pipe.applied_count(),
        pipe.book().open_orders()
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Martin Thompson et al. — *LMAX Disruptor: High Performance Alternative to Bounded Queues* (2011) & Gil Tene — *HdrHistogram / How NOT to Measure Latency*.
2. Nasdaq / CME Group — *ITCH 5.0 / OUCH / SBE Binary Market Data Protocol Specifications*.
3. Haydn Adams et al. — *Uniswap v2/v3 Core Whitepaper* (`x * y = k` AMM) & Philip Daian et al. — *Flash Boys 2.0: MEV and Consensus Instability* (IEEE S&P, 2020).
