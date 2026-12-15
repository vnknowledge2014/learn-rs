# Chương 43: Tư Duy Vibe Coding: Từ Thợ Gõ Cú Pháp Thành Tổng Đạo Diễn Kiến Trúc (The Vibe Coding Paradigm: System Architect vs Syntax Typist)

> **Vị trí trong Lộ trình Agentic AI:** **Chủ đề 8 (Ch 43–47)** tập trung vào *Vibe Coding & Spec-Driven Development cùng AI IDE* (`AGENTS.md`, `rustc` làm trọng tài, CLI `clap` + `thiserror`). Nếu bạn muốn học trực tiếp kiến trúc bộ khung tác tử từ số 0 bằng thuần `std` thay vì quy trình IDE, có thể nhảy sang **Ch 56** rồi đi thẳng **Ch 121–124** (*Fast-Track*) hoặc **Ch 86–91** (*Deep-Track*) theo bảng chọn tại [ROADMAP.md](./ROADMAP.md).

## Giới thiệu & Mục tiêu học tập

Tháng 8 năm 2012, công ty giao dịch thuật toán **Knight Capital Group** đánh mất khoảng **440 triệu USD** chỉ trong vòng `45` phút ngay sau khi thị trường chứng khoán New York mở cửa. Nguyên nhân gốc rễ không đến từ lỗi mạng hay phần cứng máy chủ: khi nâng cấp bộ định tuyến lệnh trên tám máy chủ, một máy chủ giữ lại cờ trạng thái cũ (*legacy boolean flag*) kích hoạt nhầm một đoạn mã thử nghiệm cũ từng bị vô hiệu hóa nhiều năm trước. Trong một hệ thống nơi ranh giới giữa các pha nghiệp vụ chỉ dựa vào quy ước truyền miệng và các biến nguyên thủy lỏng lẻo, không có bất kỳ hàng rào biên dịch nào ngăn trạng thái bất hợp lệ tự kích hoạt trên dây chuyền thanh toán thật.

Bước sang kỷ nguyên các mô hình ngôn ngữ lớn (*Large Language Models — LLM*), bài học của Knight Capital lặp lại ở tốc độ nhanh hơn gấp trăm lần nếu kỹ sư dùng AI theo kiểu buông thả. Đầu năm 2025, thuật ngữ **Vibe Coding** trở nên phổ biến để mô tả cách làm việc mà lập trình viên diễn đạt ý định bằng ngôn ngữ tự nhiên, giao phần lớn việc viết mã lặp đi lặp lại cho trợ lý AI và tập trung đánh giá kết quả chạy thử. Tuy nhiên, thực tế công nghiệp nhanh chóng chia phương pháp này thành hai thái cực đối lập hoàn toàn:

1. **Vibe Coding mù quáng (*YOLO Vibe Coding*)**: Người viết quăng một câu lệnh mơ hồ kiểu *"viết cho tôi hàm xử lý thanh toán"*, nhấn chấp nhận toàn bộ khối mã AI sinh ra mà không kiểm tra ranh giới kiểu dữ liệu, không xem xét cạnh biên và không đối chiếu tính bất biến nghiệp vụ. Các khảo sát bảo mật thực nghiệm trên mã nguồn sinh bởi AI liên tục ghi nhận bốn bệnh kinh niên: dùng số thực dấu phẩy động `f64` cho tiền tệ (làm rơi xu do sai số IEEE 754), nuốt lỗi bằng `.unwrap()` gây sập tiến trình lúc nửa đêm, bịa tên phương thức hoặc tên gói thư viện không tồn tại (*hallucination* / *slopsquatting*), và đánh tráo biến thể lỗi khiến hệ thống thử lại mù quáng vào một giao dịch đã thất bại vĩnh viễn.
2. **Vibe Coding có kỷ luật kiến trúc (*Architectural Vibe Coding*)**: Kỹ sư phần mềm chủ động rời bỏ vai trò **"thợ gõ cú pháp" (*Syntax Typist*)** — người đo năng suất bằng số từ gõ mỗi phút hay khả năng thuộc lòng cú pháp chuẩn — để bước lên vị thế **Tổng Đạo Diễn Kiến Trúc (*System Architect*)**. Bạn dành phần lớn năng lượng trí tuệ để khóa chặt mô hình miền (*domain model*), định nghĩa giao ước hành vi (*behavior contract*) bằng `struct`, `enum`, `newtype` và `trait`, thiết lập biên giới sở hữu (*ownership*) và vay mượn (*borrowing*), rồi giao phần hiện thực chi tiết cho AI dưới sự giám sát kép của trình biên dịch `rustc` và bộ kiểm định bất biến tự động.

Bởi vậy, **Rust 2024** sở hữu lợi thế cấu trúc vượt trội khi kết hợp cùng trợ lý AI. Trong các ngôn ngữ động như Python hay JavaScript, một ảo giác về kiểu dữ liệu hoặc một biến có thể mang giá trị rỗng vẫn khởi động trơn tru và chỉ phát nổ khi người dùng thật chạm vào nhánh rẽ hiếm gặp đó. Ngược lại, dựa trên nền tảng biểu diễn bộ nhớ phần cứng từ [Chương 01](./chuong_01.md), hệ thống quyền sở hữu và di chuyển ở [Chương 06](./chuong_06.md), quy tắc vay mượn ở [Chương 07](./chuong_07.md), vòng đời ở [Chương 08](./chuong_08.md), kiểu tổng `enum` ở [Chương 10](./chuong_10.md), xử lý lỗi `Result` ở [Chương 11](./chuong_11.md), giao ước `trait` ở [Chương 12](./chuong_12.md) và nghệ thuật mô hình hóa nghiệp vụ bằng kiểu ở [Chương 20](./chuong_20.md), trình biên dịch `rustc` hoạt động như bộ lọc toán học ngay tại thời điểm biên dịch. Nhưng Tổng Đạo Diễn Kiến Trúc luôn tỉnh táo trước một sự thật then chốt: **`rustc` chỉ chứng minh được những gì bạn đã mã hóa thành kiểu dữ liệu và chữ ký hàm**. Mọi ảo giác ngữ nghĩa nằm bên trong thân hàm — chẳng hạn dùng `<` thay vì `<=` ở biên số dư, quên trừ tiền sau khi trả mã giao dịch, hay phân loại nhầm lỗi `InvalidAccount` thành `NetworkTimeout` — đều vượt qua `rustc` bình thường và chỉ bị chặn đứng bởi bộ kiểm thử hợp đồng mà chương này trực tiếp xây dựng, làm bệ phóng cho [Kỹ nghệ Prompt & Ngữ cảnh](./chuong_44.md), [SDD & TDD cùng AI](./chuong_45.md), [Trình biên dịch làm Trọng tài](./chuong_46.md), [Dự án CLI LogPulse](./chuong_47.md) và [Kim tự tháp Kiểm thử](./chuong_55.md) (tra cứu thêm thuật ngữ tại [GLOSSARY.md](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân định ranh giới trách nhiệm giữa Tổng đạo diễn kiến trúc và trợ lý AI sinh mã.
- Áp dụng mô hình Hợp đồng trước với struct, enum, newtype và trait trong Rust 2024.
- Phân biệt lớp lỗi cấu trúc do rustc chặn với ảo giác ngữ nghĩa cần kiểm thử.
- Thiết kế bất biến tiền tệ số nguyên, khóa lũy đẳng và chuyển pha trạng thái an toàn.
- Kiểm chứng bộ hợp đồng cổng thanh toán bằng hàm kiểm định bất biến tự động.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ quy trình xây dựng phần mềm trong kỷ nguyên AI như việc **sản xuất một bộ phim hành động bom tấn chiếu rạp** có ngân sách an toàn hàng chục triệu USD. Giữa hai người cầm trịch dự án tồn tại một hố sâu ngăn cách về tư duy:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│          SO SÁNH HAI MÔ HÌNH SẢN XUẤT: THỢ GÕ CÚ PHÁP VS TỔNG ĐẠO DIỄN KIẾN TRÚC         │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│   PHIM TRƯỜNG NGHIỆP DƯ (Syntax Typist)    │   PHIM TRƯỜNG BOM TẤN (System Architect)    │
│                                            │                                             │
│ - Tự tay leo thang mắc từng bóng đèn       │ - Giữ Kịch bản phân cảnh & Luật bất biến    │
│ - Tự khâu từng cúc áo cho diễn viên        │   (Newtypes, Sum Types, Trait Contracts)    │
│ - Hoặc phó mặc hết cho đoàn đóng thế tự    │ - Giao đoàn đóng thế siêu tốc (AI) quay     │
│   nghĩ lời thoại, tự chọn cảnh quay        │   chi tiết 5 phương án trong vài giây       │
│ - Không có thanh tra cáp treo hay bảng     │ - Thanh tra an toàn `rustc` kiểm tra từng   │
│   nghiệm thu tiêu chuẩn an toàn            │   dây cáp sở hữu/mượn trước khi cho quay    │
│ -> Hết sức vì tiểu tiết hoặc cảnh quay     │ - Hội đồng nghiệm thu (`Conformance Tests`) │
│    mâu thuẫn logic nghiêm trọng!           │   bắt mọi sai lệch kịch bản bên trong cảnh! │
└────────────────────────────────────────────┴─────────────────────────────────────────────┘
```

### 1. Người thợ gõ cú pháp — kiệt sức vì chi tiết vụn vặt

Người làm phim nghiệp dư muốn tự tay gánh mọi công đoạn thủ công: tự leo giàn giáo đấu dây điện, tự vẽ từng khung hình hoạt họa, tự may từng chiếc cúc áo cho nhân vật phụ và tự vác máy quay chạy dọc đường ray. Khi chuyển sang dùng AI mà vẫn giữ thói quen cũ nhưng lại buông lỏng kiểm soát, anh ta đổi cực từ tự làm mọi thứ sang việc ném một câu mô tả mơ hồ cho đoàn diễn viên tự xoay xở: *"Quay cho tôi một cảnh rượt đuổi thật hoành tráng nhé!"*. Vì quá sa đà vào tiểu tiết cú pháp hoặc thiếu kịch bản khung chặt chẽ, nhân vật ở cảnh trước vừa mất chìa khóa xe thì cảnh sau vẫn lái cùng chiếc xe đó lao qua cầu, còn hệ thống ánh sáng chập cháy vì quá tải điện áp.

### 2. Tổng đạo diễn kiến trúc — làm chủ bản thiết kế và hệ thống kiểm định

Một Tổng Đạo Diễn Kiến Trúc chuyên nghiệp vận hành theo cơ chế bốn vai trò rạch ròi:

- **Bạn là Tổng Đạo Diễn Kiến Trúc (*System Architect*)**: Bạn nắm giữ tầm nhìn hệ thống, ranh giới giữa các mô-đun, cấu trúc dữ liệu không cho phép trạng thái sai tồn tại, bảng phân loại sự cố đầy đủ và tiêu chuẩn nghiệm thu. Thay vì tự tay viết mọi dòng code lặp lại, bạn viết bản thiết kế hợp đồng (*Contract-First*): *"Đây là kiểu `Money` chỉ chứa số nguyên đơn vị nhỏ nhất, đây là `AccountId` đã công chứng định dạng, đây là `trait PaymentGateway` nhận `&mut self` cùng `IdempotencyKey` và trả về `Result<TransactionId, PaymentError>`"*.
- **Trợ lý AI là Đoàn Diễn Viên Đóng Thế Siêu Tốc (*Implementation Crew*)**: Dựa trên khung kịch bản cứng mà bạn vừa khóa lại, AI có thể dựng năm phương án triển khai cho `impl PaymentGateway`, viết khung dữ liệu kiểm thử giả lập, hoặc chuyển đổi cấu trúc lặp nhanh hơn bàn tay con người hàng chục lần. Nếu cảnh quay thử sai góc máy, bạn bỏ đi yêu cầu quay lại mà không tiếc công sức gõ phím.
- **Trình biên dịch `rustc` là Trưởng Ban Kiểm Định An Toàn Phim Trường (*Static Safety Inspector*)**: Trước khi đoàn phim được phép bấm máy chạy thử trên CPU thật, `rustc` kiểm tra toàn bộ kết cấu vật lý của mã nguồn. Bất kỳ dây cáp bảo hiểm nào bị nối sai chuẩn (`E0308` sai kiểu dữ liệu), bị đứt gãy sở hữu (`E0382` dùng biến sau khi chuyển quyền), hay bị hai diễn viên giành giật cùng một đạo cụ vừa đọc vừa sửa (`E0502` vi phạm mượn độc quyền) đều bị còi báo động đình chỉ ngay tại cửa vào.
- **Bộ Kiểm Định Hợp Đồng (*Contract Conformance Suite*) là Hội Đồng Nghiệm Thu Kịch Bản (*Semantic Gate*)**: Trưởng ban an toàn `rustc` bảo đảm diễn viên không gãy xương hay đứt cáp, nhưng `rustc` không đọc hiểu cốt truyện! Nếu diễn viên đóng thế AI quay cảnh thanh toán rất an toàn về bộ nhớ nhưng lại quên trừ tiền trong ví khách hàng, hoặc bấm nút báo lỗi mất mạng khi khách thực ra gõ sai số tài khoản, chỉ có **bài thi nghiệm thu bất biến** mới vạch trần được sự sai lệch kịch bản đó trước khi phim ra rạp.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kinh tế học Nhận thức: Từ Tốc độ Gõ Phím sang Phễu Thu hẹp Không gian Trạng thái

Trong nhiều thập kỷ phát triển phần mềm truyền thống, thông lượng công việc của một lập trình viên thường bị đánh đồng với tốc độ biến ý tưởng trong đầu thành các token cú pháp hợp lệ trên màn hình — từ việc nhớ thứ tự đối số của thư viện chuẩn tới việc gõ chuẩn xác dấu chấm phẩy và vòng lặp lồng nhau. Khi LLM tham gia quy trình lập trình, chi phí biên để sinh ra `100` dòng mã cú pháp gần như tiệm cận `0`. Nút cổ chai kỹ thuật lập tức dịch chuyển từ **tốc độ gõ bàn phím (*Words Per Minute — WPM*)** sang **độ chính xác biểu đạt đặc tả kiến trúc (*Specification Expressiveness*)**.

Để hiểu *tại sao* kỹ sư không thể dựa vào lời nhắc bằng văn xuôi thông thường khi chỉ đạo AI, hãy nhìn vào bản chất thống kê của LLM dưới góc độ lý thuyết thông tin và đại số kiểu dữ liệu (*Algebraic Data Types*):

- Một mô hình ngôn ngữ sinh mã bằng cách dự đoán phân phối xác suất của token tiếp theo dựa trên ngữ cảnh phía trước.
- Khi bạn đưa ra một hợp đồng lỏng lẻo ở cấp độ hàm:

```rust,ignore
// ❌ Hợp đồng lỏng lẻo: lực lượng không gian đầu vào/đầu ra gần như vô hạn!
fn process_payment(account: String, amount: f64, key: String) -> Result<String, String>
```

Hãy tính xem AI có bao nhiêu "con đường hợp lệ về mặt cú pháp" nhưng **sai lệch về mặt nghiệp vụ** để lấp đầy thân hàm đó:
1. `account: String` có thể là `""`, `"   "`, hay `"ACC@01"` chứa ký tự tiêm nhiễm. Hàm có cần `.trim()` lại hay không, hay tin rằng caller đã kiểm tra? Nếu quên kiểm tra ở một nhánh, lỗ hổng *Shotgun Parsing* xuất hiện ngay lập tức.
2. `amount: f64` mang theo toàn bộ không gian $2^{64}$ mẫu bit gồm cả `NaN`, `+inf`, `-50.0`, và các giá trị bị trôi sai số thập phân như `0.30000000000000004`.
3. `key: String` không có bất biến độ dài hay cấm khoảng trắng, đồng thời chữ ký `&self` hay bỏ sót `idempotency` không bắt buộc cổng thanh toán lưu dấu vết chống trừ tiền hai lần.
4. `Result<String, String>` biến mọi lỗi nghiệp vụ thành một chuỗi tự do. Phần mã gọi phía trên không thể phân biệt lỗi tạm thời (mất kết nối mạng có thể thử lại) với lỗi bất biến vĩnh viễn (không đủ tiền hoặc thẻ hết hạn).

Ngược lại, khi Tổng Đạo Diễn Kiến Trúc khóa chặt chữ ký theo nguyên tắc **Hợp đồng trước (*Contract-First Architecture*)**, không gian khả năng của AI bị ép qua một chiếc phễu siêu hẹp:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│            PHỄU THU HẸP KHÔNG GIAN ẢO GIÁC CỦA AI BẰNG HỆ THỐNG KIỂU RUST 2024            │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│  [Tầng 0: Prompt mơ hồ] -> "Viết hàm xử lý thanh toán"                                    │
│    Lực lượng khả năng: ~∞ (f64, panic, String error, double-charge, race condition)       │
│             │                                                                             │
│             ▼  (Kiến trúc sư áp đặt Newtype + Sum Type + Borrow Contract)                 │
│  [Tầng 1: Hợp đồng khóa biên]                                                             │
│    fn charge(&mut self, acc: &AccountId, amt: Money, key: &IdempotencyKey)                │
│        -> Result<TransactionId, PaymentError>                                             │
│    ✓ acc: bắt buộc đã qua AccountId::parse() (3..=32 ASCII hợp lệ, không thể rỗng)        │
│    ✓ amt: bắt buộc Money { amount_minor: u64, currency: Currency } (không f64, không NaN) │
│    ✓ &mut self: bắt buộc quyền ghi độc quyền trên sổ cái -> loại trừ race condition       │
│    ✓ PaymentError: chỉ được trả một trong các biến thể hữu hạn đã khai báo trước          │
│             │                                                                             │
│             ▼  (rustc chứng minh AST -> HIR -> MIR Borrowck)                              │
│  [Tầng 2: Lọc bỏ mọi vi phạm kiểu, phương thức bịa đặt, Move/Borrow & Data Race]          │
│             │                                                                             │
│             ▼  (Bộ kiểm định bất biến `verify_gateway_contract` + Unit Tests)             │
│  [Tầng 3: Bắt nốt lỗi ngữ nghĩa (`<` vs `<=`, quên trừ số dư, gán nhầm biến thể lỗi)]     │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

Nhìn theo chiều sâu kỹ thuật, Contract-First không làm chậm tốc độ làm việc với AI; trái lại, nó cắt giảm tới phần lớn số vòng sửa lỗi qua lại vì AI không còn "đoán" bạn muốn lưu tiền bằng `f64` hay `u64`, không còn tự chế ra `struct` trả về tùy hứng, và bị trình biên dịch ép tuân thủ chính xác từng kiểu lỗi trong `enum PaymentError`.

---

### 2. Giải phẫu Đường ống Kiểm định 4 Tầng: Từ AI Token Stream tới `rustc` và Điểm mù Ngữ nghĩa

Để sử dụng `rustc` như một công cụ điều khiển AI hiệu quả, Tổng Đạo Diễn Kiến Trúc cần nắm rõ điều gì xảy ra bên trong trình biên dịch ngay sau khi trợ lý AI phun ra dòng token cuối cùng. Khi bạn chạy `cargo check` hoặc `rustc --edition 2024`, mã nguồn do AI viết không chạy ngay thành mã máy mà phải vượt qua bốn cổng kiểm tra tĩnh nghiêm ngặt trước khi chạm tới CPU:

1. **Tầng 1 — Bộ phân tích từ vựng & Cú pháp (*Lexer & Parser → AST*)**: Biến luồng văn bản thành Cây cú pháp trừu tượng (*Abstract Syntax Tree*). Nếu AI bị ngắt quãng giữa chừng gây thiếu ngoặc đóng `}`, gõ nhầm cú pháp macro thiếu dấu `!`, hoặc dùng từ khóa không tồn tại trong Rust 2024, Parser từ chối ngay lập tức.
2. **Tầng 2 — Giải quyết tên & Suy luận kiểu (*Name Resolution & Typeck → HIR*)**: Đây là cổng bắt hai dạng ảo giác phổ biến nhất của LLM:
   - **Ảo giác API (*API Hallucination*)**: LLM thường "nhớ nhầm" tên phương thức từ Python, Java hoặc từ một phiên bản crate khác — chẳng hạn gọi `vec.sort_descending()` hay `money.to_cents()` không hề tồn tại — kích hoạt ngay mã lỗi **`E0599`**.
   - **Lệch kiểu tường minh (*Strict Type Boundary*)**: Vì Rust **cấm tuyệt đối ép kiểu ngầm**, mọi nhầm lẫn của AI giữa `&str` và `String`, giữa `u64` và `f64`, hoặc giữa `Money` và số nguyên trần đều bị chặn đứng bằng **`E0308`**. Tương tự, gọi sai số lượng đối số của một API vừa cập nhật bị chặn bằng **`E0061`**, và bỏ sót một nhánh của `enum PaymentError` trong `match` bị chặn bằng **`E0004`**.
3. **Tầng 3 — Kiểm tra Quyền sở hữu, Vay mượn & Đồng thời (*MIR Borrow Checker & `Send`/`Sync`*)**: Trình biên dịch hạ HIR xuống Biểu diễn Trung gian (*Mid-level Intermediate Representation — MIR*), nơi phân tích luồng điều khiển theo đồ thị (*Control-Flow Graph*) và thời gian sống phi từ vựng (*Non-Lexical Lifetimes — NLL*).
   - Khi AI mang thói quen từ Python/Go truyền một `String` hoặc `Order` vào hàm rồi lại đọc tiếp ở dòng sau, luật ái lực (*affine type system*) của Rust thu hồi quyền đọc `[R]` ngay sau phép chuyển giao và báo **`E0382`**.
   - Khi AI giữ một tham chiếu đọc `&gateway` để kiểm tra số dư trước rồi vẫn cố giữ tham chiếu đó sống qua lời gọi `&mut gateway` để trừ tiền, nguyên tắc **Aliasing XOR Mutability** (nhiều `&T` hoặc đúng một `&mut T`) chặn lại bằng **`E0502`**.
   - Khi ứng dụng mở rộng sang đa luồng ([Chương 49](./chuong_49.md) và [Chương 50](./chuong_50.md)), các trait đánh dấu `Send` và `Sync` chặn mọi lỗi tranh chấp dữ liệu (*data race*) ngay lúc biên dịch.
4. **Tầng 4 — Điểm mù Ngữ nghĩa của Trình biên dịch (*The Semantic Blind Spot*)**: Đây là ranh giới phân biệt kỹ sư hệ thống thực thụ với người mê tín AI. `rustc` chứng minh **an toàn bộ nhớ (*memory safety*)** và **khớp hợp đồng kiểu (*type soundness*)**, nhưng hoàn toàn mù trước **ý nghĩa nghiệp vụ (*business semantics*)** nếu ý nghĩa đó không được mã hóa thành kiểu khác biệt! Cụ thể, cả năm lỗi nghiêm trọng sau đây đều **biên dịch sạch 0 cảnh báo** dưới `rustc --edition 2024`:
   - *Phân loại nhầm biến thể lỗi*: Trả về `Err(PaymentError::NetworkTimeout { .. })` khi tài khoản không tồn tại (đáng lẽ phải là `InvalidAccount`), đánh lừa hệ thống thử lại mù quáng nhiều lần.
   - *Lỗi biên lệch một đơn vị (`<` vs `<=`)*: Kiểm tra `if balance <= total_required` thay vì `<`, từ chối oan khách hàng có số dư vừa khít hóa đơn.
   - *Phá vỡ bảo toàn tiền tệ*: Trả về `Ok(tx_id)` và đánh dấu `OrderStatus::Paid` nhưng quên cập nhật trừ số dư trong `BTreeMap` tài khoản.
   - *Bỏ qua kiểm tra tiền tệ hoặc khóa lũy đẳng*: Tính cộng trực tiếp hai giá trị `USD` và `VND` hoặc bỏ sót tra cứu `IdempotencyKey` khiến thao tác retry trừ tiền khách hàng hai lần.
   - *Chèn `panic!` / `.unwrap()` ngầm*: Dù chữ ký trả về `Result<_, PaymentError>`, thân hàm lại gọi `.unwrap()` trên đầu vào động, biến lỗi có thể phục hồi thành sập tiến trình.

Để thấy rõ sự tương tác giữa hợp đồng kiểu, khung ngăn xếp và kiểm soát quyền truy cập `[R W O]` (*Aquascope Permission Trace*), hãy theo dõi từng dòng thực thi của `OrderProcessor<'a, G>` trong `code/ch43/src/main.rs`:

```text
MÃ NGUỒN RUST (TRONG `main` / `checkout`)           QUYỀN AQUASCOPE [R W O]      TRẠNG THÁI STACK & HEAP (64-BIT)
───────────────────────────────────────────────────────────────────────────────────────────────────────────────────
1. let mut gw = LedgerBankingGateway::new(...)?;    gw      : [R W O]            STACK: BTreeMap roots + next_seq=1
                                                                                 HEAP : nút cây tài khoản & sổ cái
2. let acc = AccountId::parse("ACC-AN-888")?;       acc     : [R - O]            STACK: ptr|len|cap (24B, đã kiểm chứng)
   let key = IdempotencyKey::parse("ORD-101-A")?;   key     : [R - O]            HEAP : "ACC-AN-888" (bất biến)
3. let mut order = Order::try_new(101, "An", amt)?; order   : [R W O]            STACK: id=101, amt=Money(16B), status=Created
4. {
     let mut proc = OrderProcessor::new(&mut gw);   gw      : [- - -] (BỊ KHÓA!)  STACK: proc.gateway = &'a mut gw (8B)
                                                    proc    : [R W O]            ▲ Không ai được đọc hay sửa `gw` trực tiếp
                                                                                   chừng nào `proc` còn giữ mượn `'a`!
5.   let receipt = proc.checkout(
         &mut order, &acc, &key)?;                  order   : [- - -] (tạm mượn)   Trong checkout(&mut self, ...):
                                                    acc,key : [R - -] (chỉ đọc)  - Kiểm tra !order.status.is_terminal()
                                                                                 - gateway.charge(acc, amt, key):
                                                                                   + kiểm tra idempotency_log
                                                                                   + tính fee = amt.apply_fee_bps()
                                                                                   + trừ balance -> cập nhật BTreeMap
                                                                                 - Ghi order.status = OrderStatus::Paid
6.   // let b = gw.balance_of(&acc);               ❌ LỖI E0502 nếu bỏ chú thích!
                                                    Lý do: `proc` vẫn đang nắm &'a mut gw và có thể dùng ở dòng 7!
7.   println!("{}", proc.audit_log().len());        proc    : [R W O] (dùng cuối của `'a`)
   } // NLL kết thúc mượn `'a` ngay tại đây!       gw      : [R W O] (MỞ KHÓA!)  `proc` bị Drop; `gw` giữ nguyên toàn bộ Heap
8. let b = gw.balance_of(&acc);                     gw      : [R - O] (ĐỌC LẠI OK) Truy vấn số dư sau thanh toán hợp lệ 100%!
```

Quan sát thật kỹ dòng `4`, `6` và `7` trong sơ đồ trên: vì Kiến trúc sư khai báo `OrderProcessor<'a, G>` giữ **`&'a mut G`** thay vì `Rc<RefCell<G>>` hay `&G` kèm khóa nội bộ ngầm, trình biên dịch ép buộc ở cấp độ toán học rằng **trong suốt phiên làm việc của `OrderProcessor`, không một đoạn mã nào do AI sinh thêm ở ngoài có thể lén lút sửa số dư hoặc đọc nửa chừng sổ cái `gw` cho tới khi bộ điều phối kết thúc vòng đời mượn `'a`**. Đồng thời, `acc` và `key` chỉ truyền theo tham chiếu bất biến `&AccountId` và `&IdempotencyKey` (`[R - -]`), nên hàm `main` vẫn giữ nguyên quyền sở hữu và tái sử dụng lại `acc`, `key` cho các lần thử lại hoặc kiểm toán tiếp theo mà không tốn dù chỉ một byte sao chép Heap (`0` lệnh `.clone()`).

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát đoạn mã dưới đây (dùng trực tiếp API của `ch43`), dự đoán xem đoạn mã có biên dịch thành công dưới `rustc --edition 2024` hay không và giải thích quyền `[R W O]` tại các dòng đánh số `(1)`, `(2)`, `(3)`:

```rust,ignore
fn inspect_while_processing(gw: &mut LedgerBankingGateway, order: &mut Order, acc: &AccountId, key: &IdempotencyKey) {
    let mut processor = OrderProcessor::new(gw);        // (1)
    let snapshot_before = gw.balance_of(acc);           // (2)
    let _ = processor.checkout(order, acc, key);        // (3)
    println!("Số dư trước khi chạy: {:?}", snapshot_before);
}
```

- **Phân tích**: Đoạn mã **BỊ TỪ CHỐI lúc biên dịch bằng lỗi `E0502: cannot borrow *gw as immutable because it is also borrowed as mutable`**!
  1. Tại `(1)`, `OrderProcessor::new(gw)` khởi tạo một **tham chiếu khả biến độc quyền (`&'a mut LedgerBankingGateway`)** lưu bên trong `processor`. Ngay từ dòng này, bản thân biến `gw` mất quyền đọc/ghi trực tiếp trong phạm vi vòng đời `'a`.
  2. Tại `(2)`, lời gọi `gw.balance_of(acc)` yêu cầu tạo một **tham chiếu chia sẻ chỉ đọc (`&LedgerBankingGateway`)** lên chính `gw`.
  3. Tại `(3)`, `processor.checkout(...)` lại sử dụng `processor` (tức vẫn cần mượn độc quyền `'a` còn sống xuyên qua dòng `(2)`). Theo quy tắc **Aliasing XOR Mutability** ([Chương 07](./chuong_07.md)), không thể tồn tại một phép đọc chia sẻ xen vào giữa khoảng sống của một tham chiếu ghi độc quyền.
  4. **Cách sửa đúng kiến trúc**: Hoặc đọc `let snapshot_before = gw.balance_of(acc);` **trước** dòng `(1)`, hoặc đọc thông qua cổng mượn chỉ đọc công khai của chính bộ điều phối `processor.gateway().balance_of(acc)` (khi mượn qua `processor`, trình biên dịch bảo đảm mọi thao tác đi qua duy nhất một đầu mối tuần tự).
</details>

---

### 3. "Parse, Don't Validate", Bố cục Bộ nhớ Zero-Cost & Số học Tiền tệ Không Sai số

Một trong những nguyên tắc kiến trúc tạo ra khác biệt lớn nhất khi chỉ đạo AI viết mã hệ thống là tư tưởng **"Parse, Don't Validate" (Hãy phân tích thành kiểu chứng thực ngay ở biên, đừng xác thực rải rác khắp thân hàm)** (đã đặt nền ở [Chương 20](./chuong_20.md)).

Hãy đặt mình vào vị trí của trợ lý AI khi đọc một đoạn mã nghiệp vụ gồm năm tầng hàm gọi nối tiếp nhau: `checkout` → `authorize` → `debit_ledger` → `emit_receipt` → `format_audit`. Nếu cả năm hàm đó đều nhận `account_id: &str`, thì ở tầng thứ ba (`debit_ledger`), AI không có cách nào biết liệu `account_id` đã được cắt khoảng trắng và kiểm tra rỗng ở tầng một hay chưa. Để tự vệ, AI hoặc sẽ *quên hoàn toàn* bước kiểm tra (gây lỗi bảo mật / dữ liệu bẩn), hoặc sẽ *nhân bản* câu lệnh `if account_id.trim().is_empty()` ở cả năm hàm (tạo ra mã thừa khó bảo trì).

Giải pháp của Tổng Đạo Diễn Kiến Trúc là **đóng gói bằng chứng kiểm tra vào trong chính kiểu dữ liệu bằng Newtype và trường riêng tư (`private field`)**:

```text
BỐ CỤC STACK / HEAP CỦA NEWTYPE & KIỂU TIỀN TỆ TRÊN KIẾN TRÚC 64-BIT (ZERO WRAPPER OVERHEAD)

1. `String` trần vs `pub struct AccountId(String);`  --> CÙNG KÍCH THƯỚC: 24 BYTE (0 BYTE PHỤ TRỘI!)
   ┌──────────────────┬────────────┬────────────┐
   │ ptr: 0x6000_0200 │ len: 10    │ cap: 10    │  -> STACK: 24 byte (align = 8)
   └────────┬─────────┴────────────┴────────────┘
            ▼
   HEAP: ['A','C','C','-','A','N','-','8','8','8']  (đã trim & chứng thực 3..=32 ASCII)
   * Nhờ `AccountId(String)` có trường `0` ở chế độ private, KHÔNG MỘT AI ngoài mô-đun có thể
     viết `AccountId("".to_string())`! Đường duy nhất tạo `AccountId` là `AccountId::parse(...)`!

2. `Money { amount_minor: u64, currency: Currency }` --> ĐÚNG 16 BYTE (`Copy`, KHÔNG CẤP PHÁT HEAP!)
   Offset:  0..=7 (8 byte)           | 8 (1B)   | 9..=15 (7 byte padding)
          ┌──────────────────────────┬──────────┬────────────────────────┐
          │ amount_minor: u64        │ currency │ padding (align = 8)    │
          └──────────────────────────┴──────────┴────────────────────────┘
   * Mỗi lần truyền `amt: Money` vào hàm chỉ chép 16 byte trên thanh ghi / Stack (2 lệnh MOV).
   * Không bao giờ chứa `NaN`, `+inf`, số âm hay sai số phần thập phân như `f64`.
```

Hai chi tiết phần cứng trong sơ đồ trên lý giải tại sao Newtype của Rust được gọi là **trừu tượng chi phí bằng không (*zero-cost abstraction*)**:
- Ở thời điểm biên dịch, `rustc` kiểm tra tính hợp pháp của `AccountId` thông qua ranh giới hiển thị (*visibility privacy*): bất kỳ hàm nào nhận `&AccountId` đều sở hữu **bằng chứng toán học** rằng chuỗi bên trong đã dài `3..=32` byte và sạch ký tự điều khiển.
- Xuống tới tầng LLVM IR và mã máy nhị phân, lớp vỏ bọc `AccountId(String)` bị triệt tiêu hoàn toàn: kích thước, độ căn chỉnh (`align = 8`) và mã lệnh sinh ra cho `AccountId` trùng khớp tuyệt đối với `String`, và khi gắn `#[repr(transparent)]` thậm chí còn tương thích ABI trực tiếp với kiểu lõi.

Bên cạnh Newtype cho định danh, việc cấm tuyệt đối kiểu `f64` khỏi mô hình tiền tệ `Money` giải quyết một cạm bẫy phần cứng mà hầu hết LLM đều mắc phải khi không có chỉ dẫn kiến trúc. Như đã chứng minh ở tầng nhị phân IEEE 754 trong [Chương 01](./chuong_01.md), số thực 64-bit chỉ biểu diễn chính xác các phân số dạng $k / 2^m$. Giá trị `0.10 USD` ($1/10$) biến thành một chuỗi bit nhị phân vô hạn tuần hoàn bị cắt làm tròn ở bit thứ 52. Khi một vòng lặp tính hóa đơn thực hiện phép cộng dồn `0.10 USD` đúng `1_000` lần (hàm `simulate_f64_vs_integer_cents(10, 1_000)` trong `code/ch43/src/main.rs`), tổng theo `f64` thu được là `99.999999999998593 USD`. Chỉ cần một dòng code AI chuyển giá trị đó sang xu nguyên bằng `(total * 100.0) as u64`, phép ép kiểu cắt phần thập phân lập tức biến `9999.9999999998593` thành **`9_999` cents** — đánh rơi mất **`1` cent thật** trên sổ sách kế toán, hoặc làm phép so sánh `total == 100.0` trả về `false`!

Bằng cách ép `Money` lưu đơn vị nhỏ nhất (`amount_minor: u64`) và thực hiện phép tính phí theo **điểm cơ bản (*basis points*, `100 bps = 1%`)** thông qua số học nguyên mở rộng lên **`u128`** ở bước trung gian:

$$\text{fee} = \left\lfloor \frac{\text{amount\_minor} \times \text{fee\_bps} + 5\,000}{10\,000} \right\rfloor$$

phương pháp này vừa loại bỏ hoàn toàn nguy cơ tràn số trung gian khi nhân `u64 * u16`, vừa thực hiện làm tròn nửa lên (*half-up rounding*) hoàn toàn tất định trên phần cứng ALU mà không chạm tới một bit số thực nào. Khi kiểm tra ngược lại giới hạn `u64` bằng `u64::try_from(...)`, mọi phép toán tài chính đều giữ độ chính xác tuyệt đối tới từng xu hoặc đồng cuối cùng.

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một trợ lý AI nhận yêu cầu viết đoạn hàm kiểm tra và thu phí đơn hàng cho hệ thống `ch43`, nhưng bạn chưa khóa kiểu `AccountId` và `Money` trước mà để AI dùng kiểu nguyên thủy. AI sinh ra đoạn mã sau:

```rust,ignore
fn ai_draft_charge(account: &str, balance_usd: f64, amount_usd: f64, fee_rate: f64) -> Result<f64, String> {
    if account.is_empty() {
        return Err("timeout".to_string());           // (A)
    }
    let total = amount_usd * (1.0 + fee_rate);       // (B)
    if balance_usd <= total {                        // (C)
        return Err("insufficient".to_string());
    }
    Ok(balance_usd - total)                          // (D)
}
```

Hãy phân tích:
1. Đoạn mã trên có vượt qua `rustc --edition 2024` không?
2. Liệt kê tối thiểu **4 lỗi kỹ thuật / nghiệp vụ nghiêm trọng** ẩn bên trong đoạn mã đó và chỉ ra cơ chế nào của `ch43` loại bỏ từng lỗi.

- **Phân tích**:
  1. Đoạn mã **biên dịch sạch 100%** với `rustc --edition 2024`! Đây chính là minh chứng sống động cho việc `rustc` không thể cứu một kiến trúc được thiết kế bằng các kiểu nguyên thủy lỏng lẻo.
  2. **Bốn lỗi nghiêm trọng ẩn bên trong**:
     - **Tại `(A)`**: Đầu vào `account: &str` cho phép chuỗi toàn khoảng trắng `"   "` lọt qua `is_empty()`, đồng thời thông báo lỗi trả nhầm `"timeout"` thay vì lỗi xác thực tài khoản! Trong `ch43`, `AccountId::parse` cắt khoảng trắng và chặn chuỗi trống/ký tự lạ ngay ở biên, còn `PaymentError::InvalidAccount` tách rạch ròi với `NetworkTimeout`.
     - **Tại `(B)`**: Dùng `f64` cho `amount_usd` và `fee_rate` khiến giá trị `0.1 + 0.2` hoặc phép nhân phần trăm bị trôi ULP, đồng thời cho phép truyền `amount_usd = -100.0` (nạp ngược tiền vào ví!) hay `NaN` (`balance_usd <= NaN` luôn là `false` — lỗ hổng vượt qua kiểm tra số dư!). Trong `ch43`, `Money::positive` dùng `u64` không dấu nên không có `NaN` hay số âm, và `apply_fee_bps` dùng số học nguyên `u128`.
     - **Tại `(C)`**: Lỗi biên lệch một đơn vị `<=` thay vì `<`: khách hàng có đúng `100.00` USD để trả hóa đơn `100.00` USD sẽ bị từ chối vô lý. Bất biến `exact_balance_boundary` trong `verify_gateway_contract` bắt ngay lỗi này.
     - **Tại `(D)`**: Trả về `Result<f64, String>` hoàn toàn không cập nhật sổ cái, không có `IdempotencyKey`, và không tách `Currency` (`USD` cộng nhầm sang `VND`). Trong `ch43`, `PaymentGateway::charge(&mut self, ...)` bắt buộc đối chiếu `Currency`, kiểm tra `IdempotencyKey` và ghi giảm số dư trong `BTreeMap`.
</details>

---

### 4. Giao ước Hành vi (`trait`), Ranh giới Mượn (`&T` vs `&mut T`) & Điều phối Tĩnh vs Động

Khi đã khóa chặt các danh từ của hệ thống bằng `struct` và `enum`, bước thứ hai của Tổng Đạo Diễn Kiến Trúc là thiết kế **động từ và giao ước tương tác** thông qua `trait`. Trong `code/ch43/src/main.rs`, hợp đồng trung tâm được đặt gọn trong `PaymentGateway`:

```rust,ignore
pub trait PaymentGateway {
    fn gateway_name(&self) -> &'static str;
    fn supported_currency(&self) -> Currency;
    fn fee_bps(&self) -> u16;
    fn balance_of(&self, account: &AccountId) -> Option<Money>;
    fn charge(
        &mut self,
        account: &AccountId,
        amount: Money,
        idempotency_key: &IdempotencyKey,
    ) -> Result<TransactionId, PaymentError>;
}
```

Tại sao từng ký hiệu tham chiếu trên chữ ký của `PaymentGateway` và `OrderProcessor<'a, G>` lại mang ý nghĩa kiến trúc sống còn khi làm việc với AI?

1. **Vì sao `charge` nhận `&mut self` thay vì `&self`?**
   Một thiết kế non tay thường viết `fn charge(&self, ...)` để "dễ gọi". Nhưng trên thực tế, một cổng thanh toán phải **thay đổi trạng thái sổ cái** (trừ số dư tài khoản, ghi nhận khóa lũy đẳng và nối bút toán kiểm toán). Nếu chữ ký chỉ là `&self`, AI muốn cập nhật số dư bên trong sẽ buộc phải lách bằng `RefCell` (đẩy lỗi tranh chấp mượn từ lúc biên dịch sang **`panic!` lúc chạy**) hoặc tệ hơn là **bỏ quên luôn bước trừ tiền** như phiên bản ngây thơ! Khai báo `&mut self` nói rõ với cả trình biên dịch lẫn AI: *"Thao tác `charge` nắm quyền thay đổi độc quyền sổ cái; mọi truy vấn đọc song song từ bên ngoài bị cấm trong suốt quá trình ghi sổ"*.
2. **Vì sao `account: &AccountId` và `idempotency_key: &IdempotencyKey` truyền theo tham chiếu mượn, còn `amount: Money` truyền theo giá trị?**
   - `AccountId` và `IdempotencyKey` đều bọc `String` sở hữu vùng nhớ trên Heap. Nếu chữ ký hàm nhận `AccountId` theo giá trị (Move), người gọi (như `OrderProcessor::checkout`) sẽ bị **mất quyền sở hữu** ngay ở lần thử đầu tiên — buộc AI phải nhét `.clone()` vô tội vạ vào mỗi vòng lặp retry khi gặp `NetworkTimeout`. Truyền `&AccountId` và `&IdempotencyKey` chỉ sao chép con trỏ `8` byte, giữ nguyên quyền sở hữu ở hàm gọi và đạt **0 cấp phát Heap phụ trợ** tại điểm gọi!
   - Ngược lại, `Money` chỉ nặng `16` byte thuần dữ liệu trên Stack và triển khai `Copy`. Truyền `Money` theo giá trị vừa nhanh hơn giải tham chiếu con trỏ qua bộ nhớ, vừa đảm bảo không bị ai sửa lén giữa đường.
3. **Điều phối Tĩnh (`OrderProcessor<'a, G: PaymentGateway>`) vs Điều phối Động (`&'a mut dyn PaymentGateway`)**:
   - Với `struct OrderProcessor<'a, G: PaymentGateway> { gateway: &'a mut G, ... }`, trình biên dịch thực hiện **Đơn hình hóa (*Monomorphization*)** ([Chương 12](./chuong_12.md)): tạo ra mã máy chuyên biệt cho từng kiểu `G` cụ thể (`LedgerBankingGateway` hoặc `SimulatedFaultyAiGateway`), cho phép LLVM nội tuyến (*inline*) trực tiếp các hàm nhỏ như `fee_bps()` và `supported_currency()` với `0` chi phí gián tiếp qua vtable.
   - Khi hệ thống thực sự cần chứa một danh sách nhiều cổng thanh toán khác loại lúc chạy (ví dụ `Vec<Box<dyn PaymentGateway>>` để chọn động theo quốc gia người dùng), vì `PaymentGateway` không dùng `Self` ở vị trí trả về hay phương thức generic, bản thân trait này **tương thích sẵn với đối tượng trait (`dyn`-compatible)** mà không cần sửa lại hợp đồng!

---

### 5. Máy trạng thái Đơn hàng, Lũy đẳng & Bộ Kiểm định Hợp đồng (`verify_gateway_contract`)

Ở tầng điều phối, sai lầm đắt giá nhất trong các hệ thống thanh toán do AI tạo ra thường liên quan tới **chuyển pha trạng thái** và **thử lại khi lỗi mạng**. Khi mạng chập chờn gây `NetworkTimeout`, hệ thống có thể đã gửi lệnh tới ngân hàng hoặc bị đứt gói tin giữa đường. Nếu một vòng lặp retry tự ý đổi mã giao dịch hoặc thử lại trên những lỗi bất biến như `InsufficientFunds` hay `CardExpired`, hệ thống vừa lãng phí tài nguyên vừa có nguy cơ trừ tiền hai lần khi mạng hồi phục.

Để dập tắt hoàn toàn rủi ro này, `ch43` tách bạch ba tầng phòng thủ phối hợp:

```text
MÁY TRẠNG THÁI ĐƠN HÀNG & CHỐNG TRỪ TIỀN HAI LẦN TRONG `ch43`

   ┌──────────────────────┐
   │ OrderStatus::Created │  (attempts = 0, chưa kết thúc)
   └──────────┬───────────┘
             │ processor.checkout(&mut order, &acc, &key)
             ▼
   ┌──────────────────────────────────────────────────────────────┐
   │  Cổng `PaymentGateway::charge` kiểm tra tuần tự:             │
   │  1. CurrencyMismatch?          -> Err (Không sửa số dư)      │
   │  2. IdempotencyKey đã tồn tại?                               │
   │     + Cùng (acc, amount)       -> Ok(tx_cũ) [0 trừ thêm!]    │
   │     + Khác tham số             -> Err(DuplicateIdempotency)  │
   │  3. CardExpired / Timeout / InvalidAccount?                  │
   │  4. balance < amount + fee?    -> Err(InsufficientFunds)     │
   │  5. Đạt hết -> trừ số dư, lưu idempotency_log + audit_trail  │
   └─────────┬──────────────────────────────────┬─────────────────┘
             │ Ok(tx_id)                        │ Err(err)
             ▼                                  ▼
   ┌────────────────────┐        ┌────────────────────────────────┐
   │ OrderStatus::Paid  │        │ err.is_retryable() == true?    │
   │  (TERMINAL = true) │        ├───────────────┬────────────────┤
   │  Cấm checkout lại! │        │ YES (Timeout) │ NO (Funds/Card)│
   │  -> InvalidState-  │        ▼               ▼                │
   │     Transition!    │  Failed(Retryable)  Failed(Terminal)    │
   └────────────────────┘   [Cho phép thử lại  [Cấm thử lại mù    │
                             bằng CÙNG `key`!]  quáng -> Terminal]│
                                 │                                │
                                 └──────► quay lại checkout ──────┘
```

Nhìn vào sơ đồ trên, ba bất biến bảo mật tài chính được thực thi đồng thời:
1. **Bảo vệ ở tầng `Order` (Chống thanh toán trùng đơn hàng)**: Một khi `Order` đã chuyển sang `OrderStatus::Paid` hoặc `OrderStatus::Failed { retryable: false, .. }`, phương thức `is_terminal()` trả về `true`. Mọi nỗ lực gọi `checkout` lần tiếp theo bị chặn ngay đầu hàm bằng `PaymentError::InvalidStateTransition` mà **không hề chạm vào cổng thanh toán**.
2. **Bảo vệ ở tầng `PaymentGateway` (Lũy đẳng theo `IdempotencyKey`)**: Giả sử một đơn hàng mới hoặc một yêu cầu tách biệt gửi lại cùng `IdempotencyKey` do sự cố ngắt kết nối ở tầng truyền tải:
   - Nếu `(account, amount)` khớp hệt bản ghi cũ, cổng thanh toán trả về đúng `TransactionId` cũ và **không trừ tiền lần thứ hai**.
   - Nếu kẻ gọi hoặc mã AI vô tình tái sử dụng `IdempotencyKey` cũ cho một số tiền hay tài khoản khác, cổng lập tức từ chối bằng `PaymentError::DuplicateIdempotency` để ngăn lộn giao dịch.
3. **Kiểm định bất biến ngữ nghĩa bằng `verify_gateway_contract`**: Vì `rustc` không thể tự kiểm tra liệu một `impl PaymentGateway` do AI mới sinh có tuân thủ đủ sáu quy tắc toán học trên hay không, Tổng Đạo Diễn Kiến Trúc tạo ra hàm kiểm định tổng quát `verify_gateway_contract<G, F>` nhận bất kỳ hàm khởi tạo cổng nào và bắn liên tiếp sáu đầu dò:
   - `exact_balance_boundary`: Số dư bằng chính xác `amount + fee` phải thành công và số dư còn đúng `0`.
   - `insufficient_funds_rollback`: Thiếu đúng `1` đơn vị nhỏ nhất phải trả về `InsufficientFunds` và giữ nguyên 100% số dư.
   - `missing_account_classification`: Tài khoản không tồn tại phải trả `InvalidAccount`, không được giả mạo `NetworkTimeout`.
   - `currency_isolation`: Khác đơn vị tiền tệ phải trả `CurrencyMismatch` và không động vào số dư.
   - `conservation_of_money`: Giao dịch hợp lệ có phí `250 bps` (`2.5%`) phải trừ đúng `amount + fee` trên số dư.
   - `idempotent_replay_and_conflict`: Gọi lại cùng khóa và cùng số tiền phải giữ nguyên số dư và trả lại đúng mã giao dịch; tái sử dụng khóa cho số tiền khác phải trả `DuplicateIdempotency`.

Trong `code/ch43/src/main.rs`, kiểu `SimulatedFaultyAiGateway` với năm biến thể `FaultMode` minh họa sống động quy trình kiểm định này: cả năm phiên bản lỗi đều **biên dịch sạch với `rustc -D warnings`**, nhưng ngay khi chạy qua `verify_gateway_contract`, từng ảo giác ngữ nghĩa bị bóc trần đích danh trong `ConformanceReport::failed_rules()`.

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử một trợ lý AI viết hàm `retry_checkout` tự động thử lại tối đa `3` lần cho mọi lỗi xuất hiện từ `processor.checkout(...)` như sau (đặt `ignore` vì thiếu phần thân bao quanh ngoài hàm):

```rust,ignore
fn ai_retry_checkout<G: PaymentGateway>(
    processor: &mut OrderProcessor<'_, G>,
    order: &mut Order,
    account: &AccountId,
    base_key: &str,
) -> Result<SettlementReceipt, PaymentError> {
    for attempt in 1..=3 {
        let key = IdempotencyKey::parse(&format!("{base_key}-TRY-{attempt}"))?;
        match processor.checkout(order, account, &key) {
            Ok(receipt) => return Ok(receipt),
            Err(_) if attempt < 3 => continue,
            Err(err) => return Err(err),
        }
    }
    unreachable!()
}
```

Đoạn mã trên biên dịch được, nhưng ẩn chứa **hai sai lầm kiến trúc nguy hiểm nào** khi đối chiếu với hợp đồng `ch43`?

- **Phân tích**:
  1. **Tạo `IdempotencyKey` mới theo số lần thử (`{base_key}-TRY-{attempt}`)**: Đây là lỗi chết người trong hệ thống phân tán! Nếu lần thử `1` thực ra đã trừ tiền thành công phía ngân hàng nhưng gói tin phản hồi bị mất mạng (*timeout* trên đường về), lần thử `2` lại gửi một khóa mới `...-TRY-2` khiến cổng thanh toán coi đó là giao dịch hoàn toàn mới (nếu gọi thẳng tới gateway hoặc qua lớp proxy không kiểm tra trạng thái đơn)! Toàn bộ các lần thử lại của cùng một lần thanh toán đơn hàng **bắt buộc phải dùng chung một `IdempotencyKey` bất biến**.
  2. **Thử lại mù quáng mọi lỗi (`Err(_)`) mà không kiểm tra `err.is_retryable()`**: Nếu lần thử `1` thất bại vì `CardExpired` hoặc `InsufficientFunds`, đó là lỗi kết thúc (`is_terminal() == true`). Lần thử `2` trong `ai_retry_checkout` sẽ lập tức bị chặn bởi `InvalidStateTransition`, làm ghi đè mất nguyên nhân lỗi gốc (`InsufficientFunds` bị che mất bởi `InvalidStateTransition` ở kết quả trả về!). Cách viết đúng là chỉ `continue` khi `err.is_retryable()` và dùng chung một `&IdempotencyKey` duy nhất truyền từ bên ngoài vào.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ trong Kỷ nguyên AI (`C/C++` vs `Python/JS/Go` vs `Rust 2024`)

Câu hỏi phổ biến từ các kỹ sư chuyển sang Rust là: *"Tại sao không Vibe Coding bằng Python hoặc TypeScript cho nhanh, mà lại chọn một ngôn ngữ khắt khe như Rust?"* Bảng đối chiếu dưới đây giải thích bản chất đánh đổi ở cấp độ hệ thống kiểu và thời gian chạy khi mã nguồn được sinh ra với tốc độ lớn bởi AI:

| Khía cạnh khi AI sinh mã | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Ảo giác kiểu & giá trị rỗng (`null`)** | Con trỏ thô và ép kiểu ngầm dễ tạo `NULL` dereference hoặc cắt hẹp số âm thầm; lỗi chỉ lộ lúc chạy. | Python/JS không kiểm kiểu tĩnh lúc chạy (hoặc lỏng ở ranh giới runtime); Go cho phép mọi con trỏ `*T` mang `nil` và dễ quên kiểm tra cặp `(val, err)`. | **Không có `null`**. Mọi giá trị vắng mặt phải qua `Option<T>`, mọi lỗi qua `Result<T, E>`; cấm ép kiểu số ngầm và bắt buộc `From`/`TryFrom`. |
| **Quản lý bộ nhớ khi AI quên dọn tài nguyên** | AI quên `free`/`delete`, tạo *Use-After-Free*, *Double Free* hoặc *Buffer Overflow* (gây ~70% lỗ hổng nghiêm trọng). | Phụ thuộc **Garbage Collector**: an toàn khỏi UAF nhưng chịu nhịp dừng *Stop-The-World* và ngốn gấp 2–5 lần RAM; vẫn rò rỉ tham chiếu vòng hoặc đóng tệp trễ. | **Ownership + Borrow Checker + RAII `Drop`** chứng minh lúc biên dịch không UAF/Double Free với **0 byte GC**. (Lưu ý: rò rỉ bộ nhớ chủ ý như `mem::forget` vẫn là safe Rust). |
| **Lỗi đồng thời khi AI viết đa luồng** | Không có hàng rào kiểu cho bộ nhớ chia sẻ; Data Race gây hỏng dữ liệu không tái hiện được (*Heisenbug*). | Python bị khóa bởi GIL; JS chạy đơn luồng sự kiện; Go có goroutine nhưng trình biên dịch không ngăn 2 goroutine ghi chung `map` gây `fatal error` lúc chạy. | Trait đánh dấu **`Send`/`Sync`** + quy tắc **`&T` XOR `&mut T`** chặn đứng Data Race ngay tại thời điểm biên dịch. |
| **Tính vét cạn trạng thái & xử lý lỗi** | `switch` thiếu nhánh hoặc rơi nhánh (*fallthrough*) biên dịch trôi qua im lặng; bỏ qua mã lỗi `int` trả về rất dễ xảy ra. | Python/JS ném ngoại lệ (*Exception*) không hiển thị trên chữ ký hàm; Go dễ lặp `if err != nil` hoặc gán `_ = fn()` nuốt lỗi âm thầm. | `match` bắt buộc **vét cạn (`E0004`)** mọi biến thể `enum`; `Result` gắn `#[must_use]` cảnh báo ngay nếu AI quên xử lý lỗi. |
| **Rủi ro phụ thuộc & thoát rào an toàn** | Dễ nhúng đoạn mã C/C++ thiếu kiểm tra biên mảng hoặc macro nguy hiểm. | Gói npm/PyPI dễ dính *slopsquatting* (AI bịa tên gói lạ) và chạy mã khởi tạo tùy ý khi cài đặt. | **`#![forbid(unsafe_code)]`** khóa chặt phạm vi hợp đồng trong tập con an toàn 100%, chuẩn `std` mạnh mẽ giảm phụ thuộc bên ngoài ở lõi nghiệp vụ. |

---

### 7. Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`) (*Effective Rust* trong Vibe Coding)

1. **Giao đề bài bằng kiểu nguyên thủy rời rạc vs Khóa bất biến bằng Newtype & Số nguyên nhỏ nhất**:
   - ❌ **Đối mẫu**: Yêu cầu AI viết `fn pay(acc: String, amount: f64, key: String) -> Result<String, String>`. Mọi hàm bên trong phải tự kiểm tra lại chuỗi rỗng, `NaN`, số âm và sai số làm tròn `0.1 + 0.2 != 0.3`.
   - ✅ **Chuẩn mực**: Định nghĩa `AccountId::parse`, `IdempotencyKey::parse`, `Money::positive(minor_units: u64, currency: Currency)` với trường nội bộ riêng tư và toán học `u128` cho tỷ lệ phí `bps`. Dữ liệu đã qua cổng vào mang bằng chứng hợp lệ suốt phần còn lại của đường ống.
2. **Dùng `.clone()` hoặc `Rc<RefCell<...>>` để "dập lỗi" Borrow Checker vs Thiết kế ranh giới mượn tường minh**:
   - ❌ **Đối mẫu**: Khi `rustc` báo `E0382` hoặc `E0502`, ra lệnh cho AI *"sửa cho hết lỗi biên dịch bằng cách thêm `.clone()`"*. Cách này che giấu lỗi thiết kế, nhân đôi cấp phát Heap vô ích hoặc biến lỗi biên dịch thành `RefCell` panic lúc chạy.
   - ✅ **Chuẩn mực**: Đọc kỹ `note:` của `rustc` để chỉnh lại hợp đồng chữ ký hàm: dữ liệu chỉ đọc truyền bằng `&AccountId` / `&IdempotencyKey`, dữ liệu sửa đổi độc quyền truyền bằng `&mut Order` / `&'a mut G`, và giải phóng mượn sớm qua phạm vi khối `{ ... }` hoặc NLL.
3. **Trả lỗi chuỗi tự do hoặc nuốt lỗi bằng `.unwrap()` vs Phân loại lỗi đại số `enum` có cờ thử lại**:
   - ❌ **Đối mẫu**: Gom mọi sự cố vào `Err(format!("lỗi: ..."))` hoặc rải `.unwrap()` trên kết quả tìm tài khoản; hệ thống thử lại mù quáng vào cả thẻ hết hạn lẫn hết tiền.
   - ✅ **Chuẩn mực**: Dùng `enum PaymentError` phân biệt rõ `VALIDATION`, `BUSINESS_RULE`, `STATE_INVARIANT`, `TRANSIENT_INFRA` (`is_retryable()`) và triển khai `Display` + `std::error::Error`. Giữ `.expect("...")` chỉ cho hằng số test hoặc mẫu kiểm định nội bộ đã chứng minh trước.
4. **Dừng lại ngay khi `cargo build` xanh vs Chạy bộ kiểm định bất biến hợp đồng**:
   - ❌ **Đối mẫu**: Tin rằng *"biên dịch được là chạy đúng"*, bỏ qua kiểm thử biên số dư `==`, sai biến thể lỗi, bảo toàn tiền tệ và lũy đẳng.
   - ✅ **Chuẩn mực**: Xây dựng hàm kiểm định tổng quát theo trait (như `verify_gateway_contract`) để tự động kiểm chứng mọi implementation do AI tạo ra trước khi ghép vào hệ thống chính.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc thụ động một khối mã lớn, hãy chạy tuần tự 5 thí nghiệm độc lập sau đây (mỗi thí nghiệm biên dịch trực tiếp bằng `rustc --edition 2024` hoặc thực hành trong Web Lab) để quan sát từng lớp kiến trúc của Hợp đồng trước khi mở toàn bộ crate `ch43`.

### Thí nghiệm 1: Newtype "Parse, Don't Validate" & Chứng minh Chi phí Bằng Không

Thí nghiệm này minh họa cách Tổng Đạo Diễn Kiến Trúc đóng gói bất biến mã tài khoản vào `AccountId` có trường riêng tư và kiểm chứng bằng `std::mem::size_of` rằng lớp vỏ bảo vệ hoàn toàn không tốn thêm byte nào so với `String`.

```rust
use std::mem::{align_of, size_of};

#[derive(Debug, Clone, PartialEq, Eq)]
struct AccountId(String);

impl AccountId {
    fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        if !(3..=32).contains(&trimmed.len()) {
            return Err(format!("độ dài '{}' phải trong khoảng 3..=32", trimmed));
        }
        if !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(format!("tài khoản '{}' chứa ký tự không hợp lệ", trimmed));
        }
        Ok(Self(trimmed.to_string()))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

fn dispatch_verified_account(acc: &AccountId) -> usize {
    // Mọi hàm phía sau KHÔNG BAO GIỜ phải kiểm tra rỗng hay trim lại!
    acc.as_str().len()
}

fn main() {
    assert_eq!(size_of::<AccountId>(), size_of::<String>());
    assert_eq!(align_of::<AccountId>(), align_of::<String>());

    let valid = AccountId::parse("  ACC_VN-01  ").expect("mã hợp lệ");
    assert_eq!(dispatch_verified_account(&valid), 9);
    assert!(AccountId::parse("   ").is_err());
    assert!(AccountId::parse("AB").is_err());
    assert!(AccountId::parse("ACC@01").is_err());

    println!(
        "AccountId='{}' | size={}B (bằng đúng String) | Kiểm chứng biên 100%!",
        valid.as_str(),
        size_of::<AccountId>()
    );
}
```

### Thí nghiệm 2: Tái hiện Sai số `f64` của AI vs Toán học Số nguyên `Money`

Thí nghiệm này chạy song song hai cách tính tiền: một hàm kiểu AI dùng `f64` cộng `0.10 USD` đúng `1_000` lần và một kiểu `Money` dùng `u64` cents cùng phép tính phí nguyên `u128` theo `bps`. Quan sát sự chênh lệch khi cắt về xu nguyên.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Currency {
    Usd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Money {
    amount_minor: u64,
    currency: Currency,
}

impl Money {
    fn apply_fee_bps(self, fee_bps: u16) -> Result<Self, &'static str> {
        if fee_bps > 10_000 {
            return Err("tỷ lệ phí vượt 100%");
        }
        let numerator = u128::from(self.amount_minor) * u128::from(fee_bps) + 5_000;
        let fee = u64::try_from(numerator / 10_000).map_err(|_| "tràn số")?;
        Ok(Self {
            amount_minor: fee,
            currency: self.currency,
        })
    }

    fn checked_add(self, rhs: Self) -> Result<Self, &'static str> {
        let sum = self
            .amount_minor
            .checked_add(rhs.amount_minor)
            .ok_or("tràn số")?;
        Ok(Self {
            amount_minor: sum,
            currency: self.currency,
        })
    }
}

fn main() {
    // 1. Cách viết AI dễ mắc: cộng dồn bằng f64
    let mut f64_total = 0.0_f64;
    for _ in 0..1_000 {
        f64_total += 0.10_f64;
    }
    let truncated_cents = (f64_total * 100.0) as u64;
    println!("f64 tổng = {f64_total:.15} USD -> ép kiểu xu = {truncated_cents} cents (BỊ MẤT 1 XU!)");
    assert_ne!(f64_total, 100.0);
    assert_eq!(truncated_cents, 9_999);

    // 2. Hợp đồng chuẩn: số nguyên cents + bps bằng u128 trung gian
    let order = Money {
        amount_minor: 10_000,
        currency: Currency::Usd,
    };
    let fee = order.apply_fee_bps(250).unwrap(); // 2.5% của 10_000 = 250 cents
    let total = order.checked_add(fee).unwrap();
    assert_eq!(total.amount_minor, 10_250);
    println!("Số nguyên chuẩn: gốc={}, phí={}, tổng={} cents", order.amount_minor, fee.amount_minor, total.amount_minor);
}
```

### Thí nghiệm 3: Giao ước `Trait` & Bộ Điều phối Mượn Độc quyền (`OrderProcessor<'a, G>`)

Thí nghiệm này minh họa kiến trúc cốt lõi của chương: Kiến trúc sư chỉ định nghĩa `trait VaultGateway` và `Processor<'a, G>` mượn `&'a mut G`, sau đó hai implementation khác nhau có thể gắn vào mà không phải sửa một dòng nào ở tầng điều phối.

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
enum ChargeError {
    MissingAccount,
    Insufficient { have: u64, need: u64 },
}

trait VaultGateway {
    fn balance(&self, acc: &str) -> Option<u64>;
    fn debit(&mut self, acc: &str, amount: u64) -> Result<String, ChargeError>;
}

struct InMemoryBank {
    balances: BTreeMap<String, u64>,
    seq: u64,
}

impl VaultGateway for InMemoryBank {
    fn balance(&self, acc: &str) -> Option<u64> {
        self.balances.get(acc).copied()
    }

    fn debit(&mut self, acc: &str, amount: u64) -> Result<String, ChargeError> {
        let bal = self.balances.get_mut(acc).ok_or(ChargeError::MissingAccount)?;
        if *bal < amount {
            return Err(ChargeError::Insufficient {
                have: *bal,
                need: amount,
            });
        }
        *bal -= amount;
        self.seq += 1;
        Ok(format!("TX-{:03}", self.seq))
    }
}

struct Processor<'a, G: VaultGateway> {
    gw: &'a mut G,
}

impl<'a, G: VaultGateway> Processor<'a, G> {
    fn new(gw: &'a mut G) -> Self {
        Self { gw }
    }

    fn pay(&mut self, acc: &str, amount: u64) -> Result<String, ChargeError> {
        self.gw.debit(acc, amount)
    }
}

fn main() {
    let mut bank = InMemoryBank {
        balances: BTreeMap::from([("ACC-01".to_string(), 5_000)]),
        seq: 0,
    };

    {
        let mut proc = Processor::new(&mut bank);
        let tx = proc.pay("ACC-01", 3_000).expect("đủ tiền");
        assert_eq!(tx, "TX-001");
        assert_eq!(
            proc.pay("ACC-01", 3_000),
            Err(ChargeError::Insufficient {
                have: 2_000,
                need: 3_000
            })
        );
    } // Mượn độc quyền `&mut bank` kết thúc tại đây

    assert_eq!(bank.balance("ACC-01"), Some(2_000));
    println!("Số dư sau điều phối: {:?}", bank.balance("ACC-01"));
}
```

### Thí nghiệm 4: Máy trạng thái Đơn hàng & Bảo vệ Lũy đẳng (*Idempotency*)

Thí nghiệm này nâng cấp quy trình thanh toán thêm lớp khóa lũy đẳng và chuyển pha hữu hạn: lỗi mạng tạm thời (`retryable: true`) cho phép gọi lại bằng chính khóa cũ mà không trừ tiền hai lần, trong khi đơn hàng đã `Paid` chặn đứng mọi lần thanh toán lặp.

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
enum TxErr {
    Timeout,
    ConflictKey,
    AlreadyPaid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    Created,
    Failed { retryable: bool },
    Paid { tx: String },
}

struct IdempotentGateway {
    balance: u64,
    fail_first_time: bool,
    seen: BTreeMap<String, (u64, String)>,
    next_id: u64,
}

impl IdempotentGateway {
    fn charge(&mut self, key: &str, amount: u64) -> Result<String, TxErr> {
        if let Some((prev_amt, prev_tx)) = self.seen.get(key) {
            return if *prev_amt == amount {
                Ok(prev_tx.clone())
            } else {
                Err(TxErr::ConflictKey)
            };
        }
        if self.fail_first_time {
            self.fail_first_time = false;
            return Err(TxErr::Timeout);
        }
        self.balance -= amount;
        self.next_id += 1;
        let tx = format!("TX-{}", self.next_id);
        self.seen.insert(key.to_string(), (amount, tx.clone()));
        Ok(tx)
    }
}

fn run_checkout(gw: &mut IdempotentGateway, phase: &mut Phase, key: &str, amt: u64) -> Result<String, TxErr> {
    if matches!(phase, Phase::Paid { .. } | Phase::Failed { retryable: false }) {
        return Err(TxErr::AlreadyPaid);
    }
    match gw.charge(key, amt) {
        Ok(tx) => {
            *phase = Phase::Paid { tx: tx.clone() };
            Ok(tx)
        }
        Err(TxErr::Timeout) => {
            *phase = Phase::Failed { retryable: true };
            Err(TxErr::Timeout)
        }
        Err(e) => {
            *phase = Phase::Failed { retryable: false };
            Err(e)
        }
    }
}

fn main() {
    let mut gw = IdempotentGateway {
        balance: 10_000,
        fail_first_time: true,
        seen: BTreeMap::new(),
        next_id: 0,
    };
    let mut order_phase = Phase::Created;

    assert_eq!(run_checkout(&mut gw, &mut order_phase, "KEY-1", 4_000), Err(TxErr::Timeout));
    assert_eq!(order_phase, Phase::Failed { retryable: true });

    let tx = run_checkout(&mut gw, &mut order_phase, "KEY-1", 4_000).unwrap();
    assert_eq!(tx, "TX-1");
    assert_eq!(gw.balance, 6_000);
    assert_eq!(run_checkout(&mut gw, &mut order_phase, "KEY-1", 4_000), Err(TxErr::AlreadyPaid));
    println!("Lũy đẳng & máy trạng thái hoạt động chuẩn xác: số dư còn {}", gw.balance);
}
```

### Thí nghiệm 5: Bộ Kiểm Định Hợp Đồng Phát hiện Ảo giác Ngữ nghĩa AI

Thí nghiệm cuối cùng xây dựng một phiên bản rút gọn của cổng kiểm định hợp đồng để chứng minh cách tự động vạch trần hai đoạn mã do AI sinh ra: một bản dùng sai dấu `<=` ở biên số dư và một bản quên trừ số dư dù cả hai đều biên dịch sạch hoàn toàn.

```rust
trait MiniGateway {
    fn balance(&self) -> u64;
    fn charge(&mut self, amount: u64) -> Result<(), &'static str>;
}

struct AiOffByOne {
    bal: u64,
}
impl MiniGateway for AiOffByOne {
    fn balance(&self) -> u64 {
        self.bal
    }
    fn charge(&mut self, amount: u64) -> Result<(), &'static str> {
        if self.bal <= amount {
            return Err("insufficient"); // LỖI NGỮ NGHĨA: dùng <= thay vì <
        }
        self.bal -= amount;
        Ok(())
    }
}

struct AiForgotDebit {
    bal: u64,
}
impl MiniGateway for AiForgotDebit {
    fn balance(&self) -> u64 {
        self.bal
    }
    fn charge(&mut self, amount: u64) -> Result<(), &'static str> {
        if self.bal < amount {
            return Err("insufficient");
        }
        Ok(()) // LỖI NGỮ NGHĨA: quên trừ `self.bal -= amount`
    }
}

fn audit_gateway<F, G>(mut make_gw: F) -> Vec<&'static str>
where
    G: MiniGateway,
    F: FnMut(u64) -> G,
{
    let mut failures = Vec::new();
    let mut exact = make_gw(1_000);
    if exact.charge(1_000).is_err() || exact.balance() != 0 {
        failures.push("exact_balance_boundary");
    }
    let mut normal = make_gw(1_000);
    if normal.charge(400).is_err() || normal.balance() != 600 {
        failures.push("conservation_of_money");
    }
    failures
}

fn main() {
    let f1 = audit_gateway(|b| AiOffByOne { bal: b });
    let f2 = audit_gateway(|b| AiForgotDebit { bal: b });
    assert_eq!(f1, vec!["exact_balance_boundary"]);
    assert_eq!(f2, vec!["exact_balance_boundary", "conservation_of_money"]);
    println!("Kiểm định tự động bắt trúng đích: AiOffByOne={f1:?}, AiForgotDebit={f2:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch43/src/main.rs`)**: Cài đặt hoàn chỉnh Kiến trúc Hợp đồng Giao ước Thanh toán không dùng `unsafe` (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, `0` cảnh báo dưới `-D warnings`, chạy tất định ngoại tuyến 100%, gồm `Currency`, `Money`, `AccountId`, `IdempotencyKey`, `TransactionId`, `PaymentError`, `OrderStatus`, `Order`, `PaymentGateway`, `LedgerBankingGateway`, `OrderProcessor`, `SimulatedFaultyAiGateway`, `verify_gateway_contract` và **`25` unit tests**. Chạy `cd code && cargo run -p ch43` và `cd code && cargo test -p ch43` để kiểm chứng toàn bộ.

---

### Giải phẫu Kiến trúc Crate `ch43` & Bất biến Kỹ thuật

Để biến triết lý Vibe Coding thành mã nguồn chuẩn công nghiệp có thể kiểm thử tự động hoàn toàn ngoại tuyến, crate [code/ch43/src/main.rs](./code/ch43/src/main.rs) được tổ chức thành bốn tầng phụ thuộc một chiều rõ ràng:

1. **Tầng 1 — Value Objects & Bảo chứng Biên (*Parse, Don't Validate*)**:
   - `Currency` (`Usd`, `Vnd`, `Eur`) và `Money { amount_minor: u64, currency: Currency }` khóa chặt đơn vị nhỏ nhất bằng số nguyên, cấm trộn lẫn hai loại tiền tệ (`CurrencyMismatch`) và thực thi phép tính phí theo `bps` trên `u128` với làm tròn nửa lên (`test_01`, `test_07`, `test_08`). Hàm `simulate_f64_vs_integer_cents` định lượng trực tiếp sự trôi ULP của `f64` khi cộng lặp `1_000` lần `0.10 USD` (`test_02`).
   - `AccountId` (`3..=32` ký tự ASCII chữ-số/`-`/`_`) và `IdempotencyKey` (`4..=64` ký tự ASCII in được không khoảng trắng) đều đóng gói trường `String` ở chế độ riêng tư, chỉ cho phép khởi tạo qua `.parse(...)` (`test_03`, `test_04`, `test_05`).
2. **Tầng 2 — Mô hình Trạng thái & Hệ thống Lỗi Đại số (`Order`, `OrderStatus`, `PaymentError`)**:
   - `PaymentError` phân rạch `12` biến thể lỗi thành `5` nhóm kiểm toán (`error_class()`), kèm hàm `is_retryable()` chỉ cho phép thử lại khi gặp lỗi hạ tầng tạm thời `NetworkTimeout` (`test_12`, `test_15`, `test_17`).
   - `Order` khóa các trường nội bộ và chỉ khởi tạo qua `Order::try_new` với bất biến `id > 0`, tên khách hàng không rỗng và số tiền dương (`test_06`). `OrderStatus` loại bỏ tổ hợp cờ rời rạc bằng đúng ba pha `Created`, `Paid`, `Failed { error, retryable, attempts }`, bảo đảm `order.status().attempts() == order.checkout_attempts()` ở mọi thời điểm.
3. **Tầng 3 — Giao ước `PaymentGateway`, `LedgerBankingGateway` & Bộ Điều phối `OrderProcessor<'a, G>`**:
   - `LedgerBankingGateway` sử dụng `BTreeMap` để giữ thứ tự tất định cho tài khoản, khóa lũy đẳng và bảng theo dõi lỗi mạng giả lập `forced_timeouts`, kết hợp `audit_trail: Vec<LedgerEntry>` và `total_settled_minor()` để bảo toàn tổng tiền hệ thống (`test_09`..`test_14`, `test_18`, `test_19`).
   - `OrderProcessor<'a, G>` giữ tham chiếu mượn độc quyền `&'a mut G`, chặn các đơn đã kết thúc (`is_terminal()`) bằng `InvalidStateTransition` trước khi gọi xuống cổng (`test_16`), đồng thời ghi `CheckoutAuditEvent` tuần tự cho cả thành công lẫn thất bại (`test_19`).
4. **Tầng 4 — Hệ thống Kiểm định Hợp đồng (`SimulatedFaultyAiGateway` & `verify_gateway_contract`)**:
   - `SimulatedFaultyAiGateway` mô phỏng `5` lỗi ngữ nghĩa hay gặp nhất của AI thông qua `FaultMode` (`WrongErrorVariantOnMissingAccount`, `OffByOneExactBalanceRejected`, `ForgotToDebitBalance`, `IgnoreCurrencyMismatch`, `BrokenIdempotencyDoubleDebit`).
   - Hàm tổng quát `verify_gateway_contract` chứng minh `LedgerBankingGateway` đạt `6/6` bất biến (`test_20`), trong khi từng biến thể lỗi của `SimulatedFaultyAiGateway` bị bắt trúng đích danh ở `test_21`..`test_25`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi trợ lý AI sinh mã Rust dựa trên hợp đồng bạn thiết kế, năm mã lỗi `rustc` dưới đây xuất hiện thường xuyên nhất và giúp bạn định hướng chính xác cho AI tự sửa ở vòng phản hồi tiếp theo:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi khi AI sinh mã | Cách khắc phục chuẩn kiến trúc |
|---|---|---|---|
| **E0308** | `mismatched types: expected 'Money', found 'f64'` | AI suy đoán theo thói quen ngôn ngữ động, truyền `f64`, `&str` hoặc số nguyên trần vào nơi hợp đồng đòi `Money`, `String` hoặc `AccountId`. | Giữ nguyên kiểu hợp đồng chặt chẽ; yêu cầu AI chuyển đổi ở biên bằng `AccountId::parse(...)` hoặc `Money::positive(...)`. |
| **E0382** | `borrow of moved value: 'acc'` | AI truyền một giá trị không cài `Copy` (như `AccountId`, `IdempotencyKey`, `String`) theo sở hữu vào hàm đầu tiên rồi vẫn đọc lại biến đó ở dòng sau. | Đổi tham số hàm tiêu thụ chỉ đọc sang mượn (`&AccountId`, `&str`); tuyệt đối không nhét `.clone()` bừa bãi làm che mất lỗi thiết kế. |
| **E0502** | `cannot borrow '*gw' as immutable because it is also borrowed as mutable` | AI vừa giữ tham chiếu mượn độc quyền `&mut gw` trong `OrderProcessor`, vừa cố đọc thẳng `gw.balance_of(...)` ở ngoài trước khi phiên xử lý kết thúc. | Đọc trạng thái qua `processor.gateway().balance_of(...)`, hoặc thu hẹp vòng đời của `processor` trong khối `{ ... }` trước khi đọc lại `gw`. |
| **E0599** | `no method named 'sort_descending' found for struct 'Vec<...>'` | LLM "ảo giác" tên phương thức không tồn tại trong thư viện chuẩn Rust, hoặc quên đưa `trait` tương ứng (`use ...`) vào tầm vực hiện tại. | Đối chiếu lại tài liệu chuẩn Rust và giao ước `trait`; yêu cầu AI dùng đúng API chuẩn (ví dụ `.sort_by(\|a, b\| b.cmp(a))`) hoặc bổ sung `use`. |
| **E0061** | `this method takes 3 arguments but 2 arguments were supplied` | AI nhớ chữ ký phiên bản cũ (thiếu `IdempotencyKey` hoặc `Currency`) khi gọi vào trait hợp đồng mới của kiến trúc sư. | Gửi nguyên văn chữ ký mới trong hợp đồng `PaymentGateway` để AI bổ sung đủ tham số bắt buộc thay vì tự bịa giá trị rỗng. |

### Thử nghiệm cố tình sai (`❌` — Không biên dịch được)

Đoạn mã dưới đây tái hiện hai lớp lỗi `rustc` kinh điển phát sinh khi AI tự ý gọi vào hệ thống `ch43`: đầu tiên là lỗi sai kiểu dữ liệu (`E0308` ở pha kiểm tra kiểu), và tiếp theo là cặp lỗi sở hữu / vay mượn (`E0502` + `E0382` ở pha kiểm tra mượn MIR):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI E0308 (pha Typeck chặn trước khi chạy Borrow Checker):
fn broken_money_literal() {
    let _bad_amt: Money = 10_000; // E0308: expected `Money`, found integer
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0308]: mismatched types
 --> src/main.rs:2:27
  |
2 |     let _bad_amt: Money = 10_000;
  |                   -----   ^^^^^^ expected `Money`, found integer
  |                   |
  |                   expected due to this
```

Khi kiểu dữ liệu đã đúng (`Money::new(...)`), đoạn mã dưới đây tiếp tục chạm rào cản Borrow Checker với đồng thời `E0502` và `E0382`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI E0502 & E0382 (dùng `rust,ignore` để minh họa lỗi thực tế):
fn take_account_ownership(acc: AccountId) -> usize {
    acc.as_str().len()
}

fn broken_ai_checkout(
    gw: &mut LedgerBankingGateway,
    order: &mut Order,
    acc: AccountId,
    key: &IdempotencyKey,
) {
    let len = take_account_ownership(acc);       // `acc` bị Move vào hàm!
    let mut processor = OrderProcessor::new(gw); // mượn độc quyền `&mut gw`
    let before = gw.balance_of(&acc);            // E0502 (trên `gw`) + E0382 (trên `acc`)!
    let _ = processor.checkout(order, &acc, key);
    println!("len={len}, before={before:?}");
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024` bóc tách chính xác từng mốc vi phạm:

```text
error[E0502]: cannot borrow `*gw` as immutable because it is also borrowed as mutable
  --> src/main.rs:14:18
   |
13 |     let mut processor = OrderProcessor::new(gw);
   |                                             -- mutable borrow occurs here
14 |     let before = gw.balance_of(&acc);
   |                  ^^ immutable borrow occurs here
15 |     let _ = processor.checkout(order, &acc, key);
   |             --------- mutable borrow later used here

error[E0382]: borrow of moved value: `acc`
  --> src/main.rs:14:32
   |
 9 |     acc: AccountId,
   |     --- move occurs because `acc` has type `AccountId`, which does not implement the `Copy` trait
...
12 |     let len = take_account_ownership(acc);
   |                                      --- value moved here
13 |     let mut processor = OrderProcessor::new(gw);
14 |     let before = gw.balance_of(&acc);
   |                                ^^^^ value borrowed here after move
   |
note: consider changing this parameter type in function `take_account_ownership` to borrow instead if owning the value isn't necessary
  --> src/main.rs:2:32
   |
 2 | fn take_account_ownership(acc: AccountId) -> usize {
   |    ----------------------      ^^^^^^^^^ this parameter takes ownership of the value
   |    |
   |    in this function
help: consider cloning the value if the performance cost is acceptable
   |
12 |     let len = take_account_ownership(acc.clone());
   |                                         ++++++++
```

Hãy đặc biệt chú ý vào hai dòng **`note:`** và **`help:`** ở lỗi `E0382` phía trên — đây là bài học sinh tồn dành cho Tổng Đạo Diễn Kiến Trúc khi làm việc với AI: trình gợi ý tự động `help:` thường đề xuất `.clone()` một cách máy móc để dập tắt lỗi biên dịch nhanh nhất, trong khi dòng **`note:`** mới chỉ ra nguyên nhân kiến trúc thực sự là hàm `take_account_ownership` lẽ ra chỉ nên mượn `&AccountId`. Một lập trình viên thụ động sẽ chấp nhận mọi gợi ý `.clone()` của AI; Tổng Đạo Diễn Kiến Trúc luôn đọc `note:` để sửa chữ ký về mượn tham chiếu chuẩn xác.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Dịch chuyển từ Thợ gõ cú pháp sang Tổng Đạo Diễn Kiến Trúc**: Hiệu suất lập trình cùng AI không còn đo bằng tốc độ gõ phím (WPM), mà bằng độ chặt của bản đặc tả kiểu dữ liệu, giao ước hành vi và bộ tiêu chí nghiệm thu bất biến.
2. **Hợp đồng trước (*Contract-First*) thu hẹp không gian ảo giác của AI**: Kết hợp Newtype riêng tư (*Parse, Don't Validate*), kiểu tổng `enum` (*Make Illegal States Unrepresentable*), số nguyên đơn vị nhỏ nhất (`Money`) thay cho `f64`, và `trait` có kỷ luật mượn `&T` / `&mut T` để ép mã AI sinh ra vào đúng đường ray kiến trúc.
3. **Biết rõ ranh giới sức mạnh của `rustc`**: Trình biên dịch chặn hiệu quả lỗi sai kiểu (`E0308`), ảo giác phương thức (`E0599`), lỗi sở hữu (`E0382`), xung đột mượn (`E0502`), thiếu nhánh `match` (`E0004`) và tranh chấp đa luồng; nhưng `rustc` không tự bắt được lỗi ngữ nghĩa như `<` vs `<=`, quên trừ số dư, hay gán nhầm biến thể lỗi.
4. **Kiểm định bất biến sau sinh mã là bắt buộc**: Luôn có một bộ kiểm định hợp đồng tổng quát (như `verify_gateway_contract`) kiểm tra biên số dư, hoàn trả khi lỗi, bảo toàn tiền tệ, cô lập tiền tệ và lũy đẳng `IdempotencyKey` trên mọi implementation mới.
5. **Đọc `note:` thay vì mù quáng chạy theo `help:`**: Khi phản hồi lỗi `rustc` ngược lại cho AI, luôn yêu cầu sửa đúng ranh giới mượn tham chiếu thay vì lạm dụng `.clone()` hay `.unwrap()` để im lỗi tạm thời.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Thiết kế Hợp đồng Kho hàng An toàn theo Nguyên tắc Newtype & Sum Type)**:
   Xây dựng một hợp đồng quản lý kho hàng theo phong cách *Contract-First* gồm:
   - Newtype `Sku(String)` với `Sku::parse(&str) -> Result<Self, InventoryError>` (cắt khoảng trắng, không rỗng, chỉ chấp nhận chữ/số ASCII hoặc `-`).
   - Kiểu cấu trúc `Item { pub sku: Sku, pub name: String, pub quantity: u32 }`.
   - Kiểu tổng `InventoryError` gồm `InvalidSku(String)`, `OutOfStock { available: u32, requested: u32 }`, `ItemNotFound(String)`, `QuantityOverflow`.
   - Giao ước `trait InventoryService` có `add_stock(&mut self, sku: &Sku, amount: u32) -> Result<u32, InventoryError>`, `deduct_stock(&mut self, sku: &Sku, amount: u32) -> Result<u32, InventoryError>`, và `available(&self, sku: &Sku) -> u32`.
   - Cài đặt `MemoryInventory` với trường `stock: std::collections::BTreeMap<Sku, u32>` và kiểm chứng đầy đủ biên cộng tràn (`checked_add`), thiếu hàng, không tìm thấy SKU trong hàm `inventory_contract_works` và `fn main()`.

2. **Bài tập 2 (Trung bình — Chẩn đoán & Sửa ba Ảo giác Kinh điển của AI trên Dòng tiền)**:
   Một trợ lý AI viết hàm tổng kết hóa đơn sau đây nhưng gặp đồng thời lỗi `E0382`, dùng `f64` gây sai số làm tròn và làm rơi mất bằng chứng kiểm toán:
   ```rust,ignore
   fn ai_buggy_summary(acc: AccountId, items_usd: &[f64]) -> (String, f64) {
       let msg = format!("Tài khoản {}", acc.as_str());
       let total: f64 = items_usd.iter().sum();
       println!("Đang khóa cho: {}", acc.as_str());
       let moved = acc;
       println!("In lại lần nữa: {}", acc.as_str()); // E0382!
       let _ = moved;
       (msg, total)
   }
   ```
   Sử dụng trực tiếp `AccountId`, `Currency`, `Money` từ `code/ch43/src/main.rs`, hãy viết hàm `architect_exact_summary(acc: &AccountId, items_cents: &[u64], currency: Currency) -> Result<(String, Money), PaymentError>` sao cho:
   - Mượn `&AccountId` để không phát sinh Move hay `.clone()`.
   - Cộng toàn bộ `items_cents` vào `Money` bằng `checked_add` (trả về `ArithmeticOverflow` nếu tràn `u64`, trả về `InvalidAmount` nếu tổng bằng `0`).
   - Kiểm chứng cả trường hợp cộng `1_000` phần tử `10` cents ra đúng `10_000` cents không sai số và trường hợp tràn số `u64::MAX`.

3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch43`: Bộ Điều phối Lô & Kiểm định Cổng Tùy biến)**:
   Sử dụng trực tiếp các kiểu công khai `Currency`, `Money`, `AccountId`, `IdempotencyKey`, `Order`, `OrderStatus`, `OrderProcessor`, `PaymentGateway`, `LedgerBankingGateway`, `PaymentError` và `verify_gateway_contract` từ `code/ch43/src/main.rs`:
   - Viết hàm `run_resilient_batch(processor: &mut OrderProcessor<'_, LedgerBankingGateway>, jobs: &mut [(Order, AccountId, IdempotencyKey)], max_retries_per_order: u32) -> (usize, usize, u64)` thực hiện:
     - Với mỗi đơn hàng trong `jobs`, thử gọi `processor.checkout(order, account, key)` bằng **cùng một `IdempotencyKey` bất biến**; nếu gặp lỗi mà `err.is_retryable()` là `true`, tự động thử lại tối đa `max_retries_per_order` lần. Nếu gặp lỗi không thể thử lại (`!err.is_retryable()`), dừng thử lại ngay cho đơn đó.
     - Trả về bộ ba `(paid_count, failed_count, total_settled_minor)`.
   - Viết `fn main()` thiết lập một `LedgerBankingGateway` có phí `200 bps` (`2%`), cho một tài khoản gặp `2` lần `NetworkTimeout` rồi thành công ở lần thử thứ `3`, một đơn thành công thẳng, và một đơn thiếu số dư; đồng thời gọi `verify_gateway_contract` xác nhận cổng đạt `6/6` bất biến.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `BTreeMap<Sku, u32>` để mọi thao tác tra cứu và in ấn luôn tất định. Trong `add_stock`, dùng `checked_add` để trả về `InventoryError::QuantityOverflow` thay vì tràn vòng; trong `deduct_stock`, nếu chưa có khóa trong `stock` thì trả `InventoryError::ItemNotFound`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sku(String);

impl Sku {
    pub fn parse(raw: &str) -> Result<Self, InventoryError> {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(InventoryError::InvalidSku(raw.to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub struct Item {
    pub sku: Sku,
    pub name: String,
    pub quantity: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum InventoryError {
    InvalidSku(String),
    OutOfStock { available: u32, requested: u32 },
    ItemNotFound(String),
    QuantityOverflow,
}

pub trait InventoryService {
    fn add_stock(&mut self, sku: &Sku, amount: u32) -> Result<u32, InventoryError>;
    fn deduct_stock(&mut self, sku: &Sku, amount: u32) -> Result<u32, InventoryError>;
    fn available(&self, sku: &Sku) -> u32;
}

pub struct MemoryInventory {
    pub stock: BTreeMap<Sku, u32>,
}

impl MemoryInventory {
    pub fn new() -> Self {
        Self {
            stock: BTreeMap::new(),
        }
    }
}

impl InventoryService for MemoryInventory {
    fn add_stock(&mut self, sku: &Sku, amount: u32) -> Result<u32, InventoryError> {
        let current = self.stock.get(sku).copied().unwrap_or(0);
        let updated = current
            .checked_add(amount)
            .ok_or(InventoryError::QuantityOverflow)?;
        self.stock.insert(sku.clone(), updated);
        Ok(updated)
    }

    fn deduct_stock(&mut self, sku: &Sku, amount: u32) -> Result<u32, InventoryError> {
        let on_hand = self
            .stock
            .get_mut(sku)
            .ok_or_else(|| InventoryError::ItemNotFound(sku.as_str().to_string()))?;
        if *on_hand < amount {
            return Err(InventoryError::OutOfStock {
                available: *on_hand,
                requested: amount,
            });
        }
        *on_hand -= amount;
        Ok(*on_hand)
    }

    fn available(&self, sku: &Sku) -> u32 {
        self.stock.get(sku).copied().unwrap_or(0)
    }
}

fn inventory_contract_works() {
    let mut inv = MemoryInventory::new();
    let sku1 = Sku::parse("  SKU-01 ").unwrap();
    let sku_missing = Sku::parse("SKU-99").unwrap();
    let item = Item {
        sku: sku1.clone(),
        name: "Bàn phím cơ".to_string(),
        quantity: 10,
    };

    assert!(matches!(Sku::parse("   "), Err(InventoryError::InvalidSku(_))));
    assert_eq!(inv.add_stock(&item.sku, item.quantity), Ok(10));
    assert_eq!(inv.deduct_stock(&sku1, 4), Ok(6));
    assert_eq!(inv.available(&sku1), 6);
    assert_eq!(
        inv.deduct_stock(&sku1, 100),
        Err(InventoryError::OutOfStock {
            available: 6,
            requested: 100
        })
    );
    assert_eq!(
        inv.deduct_stock(&sku_missing, 1),
        Err(InventoryError::ItemNotFound("SKU-99".to_string()))
    );
    assert_eq!(
        inv.add_stock(&sku1, u32::MAX),
        Err(InventoryError::QuantityOverflow)
    );
}

fn main() {
    inventory_contract_works();
    println!("Bài tập 1: Hợp đồng kho hàng hoạt động chuẩn xác!");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Nhận `acc: &AccountId` để mượn chỉ đọc thay vì chiếm quyền sở hữu. Khởi tạo `let mut total = Money::new(0, currency);`, lặp qua `items_cents`, tạo từng `Money::new(c, currency)` rồi gọi `total = total.checked_add(...) ?`. Cuối cùng dùng `Money::positive(total.amount_minor(), currency)?` để bảo đảm tổng phải lớn hơn `0`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn architect_exact_summary(
    acc: &AccountId,
    items_cents: &[u64],
    currency: Currency,
) -> Result<(String, Money), PaymentError> {
    let mut total = Money::new(0, currency);
    for &cents in items_cents {
        total = total.checked_add(Money::new(cents, currency))?;
    }
    let verified_total = Money::positive(total.amount_minor(), currency)?;
    let msg = format!("Tài khoản {} đã tổng hợp {} món", acc.as_str(), items_cents.len());
    Ok((msg, verified_total))
}

fn main() {
    let acc = AccountId::parse("ACC-EX2-01").unwrap();
    let thousand_dimes = vec![10_u64; 1_000];
    let (msg, total) = architect_exact_summary(&acc, &thousand_dimes, Currency::Usd).unwrap();

    // `acc` vẫn còn nguyên quyền sở hữu sau khi cho hàm mượn `&acc`!
    assert_eq!(acc.as_str(), "ACC-EX2-01");
    assert_eq!(total.amount_minor(), 10_000);
    assert_eq!(
        architect_exact_summary(&acc, &[0, 0], Currency::Usd),
        Err(PaymentError::InvalidAmount {
            amount_minor: 0,
            reason: "số tiền giao dịch phải lớn hơn 0"
        })
    );
    assert_eq!(
        architect_exact_summary(&acc, &[u64::MAX, 1], Currency::Usd),
        Err(PaymentError::ArithmeticOverflow)
    );
    println!("{msg} -> chính xác tuyệt đối: {total}");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong vòng lặp từng `(order, account, key)` của `jobs`, chạy vòng `for attempt in 0..=max_retries_per_order` gọi `processor.checkout(order, account, key)`. Nếu `Ok(receipt)` thì cộng `paid_count += 1`, `total_settled_minor += receipt.total_debited.amount_minor()`, rồi `break`. Nếu `Err(err)` mà `!err.is_retryable()` hoặc `attempt == max_retries_per_order`, cộng `failed_count += 1` và `break`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn run_resilient_batch(
    processor: &mut OrderProcessor<'_, LedgerBankingGateway>,
    jobs: &mut [(Order, AccountId, IdempotencyKey)],
    max_retries_per_order: u32,
) -> (usize, usize, u64) {
    let mut paid_count = 0_usize;
    let mut failed_count = 0_usize;
    let mut total_settled_minor = 0_u64;

    for (order, account, key) in jobs.iter_mut() {
        for attempt in 0..=max_retries_per_order {
            match processor.checkout(order, account, key) {
                Ok(receipt) => {
                    paid_count += 1;
                    total_settled_minor += receipt.total_debited.amount_minor();
                    break;
                }
                Err(err) => {
                    if !err.is_retryable() || attempt == max_retries_per_order {
                        failed_count += 1;
                        break;
                    }
                }
            }
        }
    }

    (paid_count, failed_count, total_settled_minor)
}

fn main() {
    let acc1 = AccountId::parse("ACC-BATCH-01").unwrap();
    let acc2 = AccountId::parse("ACC-BATCH-02").unwrap();

    let mut gw = LedgerBankingGateway::new("BatchLedger", Currency::Usd, 200).unwrap();
    gw.open_account(acc1.clone(), Money::new(100_000, Currency::Usd))
        .unwrap();
    gw.open_account(acc2.clone(), Money::new(5_000, Currency::Usd))
        .unwrap();
    // Tài khoản 1 gặp 2 lần lỗi mạng tạm thời rồi thành công ở lần thử thứ 3
    gw.set_forced_transient_failures(&acc1, 2);

    let mut jobs = vec![
        (
            Order::try_new(1, "Khách 1", Money::new(10_000, Currency::Usd)).unwrap(),
            acc1.clone(),
            IdempotencyKey::parse("BATCH-KEY-01").unwrap(),
        ),
        (
            Order::try_new(2, "Khách 2", Money::new(20_000, Currency::Usd)).unwrap(),
            acc1.clone(),
            IdempotencyKey::parse("BATCH-KEY-02").unwrap(),
        ),
        (
            Order::try_new(3, "Khách 3", Money::new(8_000, Currency::Usd)).unwrap(),
            acc2.clone(),
            IdempotencyKey::parse("BATCH-KEY-03").unwrap(),
        ),
    ];

    let (paid, failed, settled) = {
        let mut proc = OrderProcessor::new(&mut gw);
        run_resilient_batch(&mut proc, &mut jobs, 3)
    };

    assert_eq!(paid, 2);
    assert_eq!(failed, 1);
    // 10_000 + 200 = 10_200; 20_000 + 400 = 20_400 => tổng 30_600
    assert_eq!(settled, 30_600);
    assert_eq!(gw.total_settled_minor().unwrap(), 30_600);
    assert_eq!(jobs[0].0.checkout_attempts(), 3);
    assert!(matches!(jobs[0].0.status(), OrderStatus::Paid { .. }));
    assert_eq!(jobs[2].0.checkout_attempts(), 1);
    assert!(jobs[2].0.status().is_terminal());

    let report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
        let mut audit_gw = LedgerBankingGateway::new("AuditLedger", currency, fee_bps).unwrap();
        audit_gw.open_account(acc.clone(), bal).unwrap();
        audit_gw
    });
    assert!(report.is_compliant());
    assert_eq!(report.passed_count(), 6);
    println!("Batch hoàn tất: paid={paid}, failed={failed}, settled={settled} cents, conformance=6/6!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Andrej Karpathy — *Software 3.0 & Spec-Driven AI Engineering* (2025): vai trò kiến trúc sư, quản trị ngữ cảnh và vòng lặp kiểm chứng.
2. Kent Beck — *Test-Driven Development: By Example* (Addison-Wesley, 2002): dùng TDD làm trọng tài khách quan khi cộng tác với AI.
3. Rust CLI Working Group — *Command Line Applications in Rust* (<https://rust-cli.github.io/book/>) & *`clap` v4 / `thiserror` v2 Documentation*.
