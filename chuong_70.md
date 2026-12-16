# Chương 70: Blockchain từ đầu — SHA-256, Cây Merkle, UTXO & Bằng chứng công việc (Building a Blockchain from Scratch)

## Giới thiệu & Mục tiêu học tập

Trong suốt hành trình từ [Chương 01](./chuong_01.md) đến [Chương 69](./chuong_69.md), mọi hệ thống chúng ta xây dựng — từ bộ lưu trữ Key-Value dùng nhật ký ghi trước WAL ([Chương 34](./chuong_34.md), [Chương 36](./chuong_36.md)) cho đến động cơ khớp lệnh tài chính có độ trễ thấp ([Chương 69](./chuong_69.md)) — đều đứng trên một giả định ngầm: **tồn tại một máy chủ trung tâm hoặc một tập vận hành viên đáng tin cậy nắm quyền quyết định đâu là trạng thái đúng của sổ cái**. Khi người điều hành nâng cấp cơ sở dữ liệu hoặc giải quyết xung đột, chỉ cần một bảng tính trạng thái duy nhất làm trọng tài. Chương 70 gỡ bỏ hoàn toàn giả định đó để trả lời một câu hỏi nền tảng của khoa học máy tính phân tán: *làm thế nào để một mạng lưới các máy tính xa lạ có thể duy trì chung một cuốn sổ cái bất biến, chống giả mạo lịch sử và chống tiêu một đồng tiền hai lần, chỉ từ các phép toán bit, cấu trúc cây, tập trạng thái UTXO và cơ chế đồng thuận tốn công sức?*

Blockchain thường được thổi phồng như một công nghệ huyền bí, nhưng dưới góc nhìn kỹ thuật hệ thống, toàn bộ kiến trúc lõi của một chuỗi khối kiểu Bitcoin thực chất là sự tổng hợp thanh lịch của **bốn ý tưởng mật mã và cấu trúc dữ liệu ra đời từ thập niên 1970–1990**:

| Thành phần | Ý tưởng cốt lõi | Nguồn gốc học thuật | Vai trò trong `code/ch70/src/main.rs` |
|---|---|---|---|
| **Hàm băm mật mã** | Đổi `1` bit đầu vào làm đổi xấp xỉ một nửa số bit đầu ra; không đảo ngược được | Ralph Merkle & Ivan Damgård (1979–1989); chuẩn FIPS 180-4 | `sha256`, `sha256d`, newtype `Hash256` định danh khối và giao dịch |
| **Cây Merkle** | Chứng minh một phần tử thuộc tập $n$ phần tử chỉ bằng $\lceil \log_2 n \rceil$ giá trị băm | Ralph Merkle (1979) | `MerkleTree`, `ProofStep`, nén toàn bộ giao dịch khối về một `merkle_root` |
| **Chuỗi băm bất biến** | Mỗi trang ghi dấu băm trang trước; sửa quá khứ làm đứt gãy toàn bộ chuỗi phía sau | Stuart Haber & W. Scott Stornetta (1991) | `BlockHeader::prev_block_hash`, kiểm tra `UnknownParent` và nhánh phụ |
| **Bằng chứng công việc** | Tìm lời giải rất đắt đỏ theo cấp số nhân, nhưng kiểm tra chỉ mất đúng một phép băm | Cynthia Dwork & Moni Naor (1992); Adam Back Hashcash (1997) | `Block::mine`, `leading_zero_bits()`, `Chain::work` (`u128`) |

Đột phá thực sự mà Satoshi Nakamoto bổ sung năm 2008 không nằm ở một hàm băm mới nào, mà nằm ở **kiến trúc ghép nối bốn thành phần trên với mô hình sổ cái UTXO và động cơ khuyến khích kinh tế**: gắn phần thưởng khối (`block_reward`) và phí giao dịch vào việc mở rộng nhánh chứa nhiều công việc hợp lệ nhất, biến hành vi gian lận lịch sử trở thành bài toán tốn chi phí tính toán lớn hơn cả việc tuân thủ luật chơi.

Khi triển khai một nút mạng blockchain thực thụ, những sai lệch nhỏ nhất ở ranh giới đệm byte, tuần tự hóa giao dịch, cây Merkle hay quy tắc chọn nhánh đều có thể bẻ gãy sự đồng thuận toàn cầu và gây thiệt hại tài chính tức thì:

1. **Sự cố Tách chuỗi Bitcoin Tháng 3/2013 (`BIP50` — Tái tổ chức `24` khối và giao dịch tiêu hai lần ~\$10.000 USD)**: Ngày 11/03/2013, mạng Bitcoin chứng kiến một vụ phân tách bất ngờ tại khối `#225430`. Các nút chạy Bitcoin `0.8.0` (chuyển sang động cơ lưu trữ LevelDB) chấp nhận một khối lớn có quá nhiều đầu vào cần khóa bản ghi, trong khi các nút chạy bản `0.7.x` (dùng BerkeleyDB với ngưỡng cứng `max_lock_objects` mặc định) từ chối chính khối hợp lệ đó vì tràn bộ khóa nội bộ của cơ sở dữ liệu! Mạng lưới bị xé đôi trong hơn `6` giờ: hai nhánh song song tiếp tục được đào cho tới khi cộng đồng đồng thuận hạ cấp tạm thời về bản `0.7` để giữ nhánh cũ thắng lại sau một cú **tái tổ chức (*chain reorganization — reorg*) dài `24` khối**. Trong khoảng thời gian tách chuỗi đó, một kẻ tấn công đã lợi dụng độ trễ đồng bộ để thực hiện thành công một giao dịch tiêu hai lần (*double-spend*) trị giá khoảng **\$10.000 USD** trên hệ thống OKPay — minh chứng sống động rằng bất kỳ sai khác tất định nào khi kiểm tra khối và chọn nhánh đều có thể khiến các giao dịch "đã xác nhận" biến mất khỏi lịch sử chính thống.
2. **Lỗ hổng Cây Merkle `CVE-2012-2459` (Nhân đôi nút lẻ tạo va chạm gốc Merkle)**: Khi số lượng giao dịch trong một khối không phải là lũy thừa của `2`, đặc tả gốc của Bitcoin xử lý tầng có số lượng nút lẻ bằng cách **nhân đôi nút cuối cùng** trước khi băm cặp lên tầng trên. Thiết kế tưởng chừng vô hại này mở ra một khe hở tinh vi: danh sách `[A, B, C]` và danh sách `[A, B, C, C]` cho ra **cùng một `merkle_root` giống hệt nhau từng bit**. Một nút mạng xấu có thể nhận khối hợp lệ `[A, B, C]`, sửa nội dung bằng cách nhân bản giao dịch cuối thành `[A, B, C, C]` mà vẫn giữ nguyên `BlockHeader` (và bằng chứng công việc hợp lệ!) rồi gửi cho nạn nhân. Nếu nút nạn nhân đánh dấu mã băm khối đó vào danh sách đen là "khối lỗi" trước khi kiểm tra trùng giao dịch, nó sẽ từ chối luôn cả khối thật hợp lệ có cùng mã băm đầu khối!
3. **Lỗi Trùng Mã Coinbase (`BIP30` / `BIP34`) & Tấn công Mở rộng Độ dài Merkle–Damgård**: Ở giai đoạn đầu của Bitcoin, giao dịch tạo tiền (*coinbase*) không mang chiều cao khối, nên hai khối khác nhau (`#91842` và `#91880`) trả thưởng cùng số tiền về cùng một địa chỉ đã sinh ra **hai giao dịch có `txid` trùng hệt nhau**, âm thầm ghi đè lên UTXO cũ trong cơ sở dữ liệu cho tới khi đề xuất **BIP34** bắt buộc nhúng chiều cao khối vào coinbase (`coinbase_height` trong `ch70`). Đồng thời, vì hàm băm đơn `SHA-256` dựa trên kiến trúc chuỗi khối nén **Merkle–Damgård**, nếu biết $H(m)$ và độ dài của $m$, kẻ tấn công có thể nối thêm đệm và dữ liệu giả $x$ để tính ra $H(m \parallel \text{pad}(m) \parallel x)$ mà không cần biết $m$; việc băm kép `sha256d(x) = sha256(sha256(x))` khóa chặt lỗ hổng mở rộng độ dài đó bằng một đầu ra cố định `32` byte.

Chương này dẫn bạn tự tay xây dựng lại toàn bộ bộ máy cốt lõi của một blockchain từ con số không bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` thư viện ngoài) trong crate `code/ch70/src/main.rs`: từ các phép xoay bit modulo $2^{32}$ của SHA-256, cây Merkle có bằng chứng gộp, sổ cái UTXO phát hiện tiêu hai lần, cho tới thợ đào Proof of Work và máy trạng thái chuỗi khối có khả năng tái tổ chức nhánh tự động. Kiến thức trong chương kết nối trực tiếp với biểu diễn bit và số học modulo ([Chương 01](./chuong_01.md), [Chương 03](./chuong_03.md)), sở hữu, vay mượn và xử lý lỗi tường minh ([Chương 06](./chuong_06.md)–[Chương 11](./chuong_11.md)), mô hình hóa miền bằng kiểu bọc Newtype `Hash256` ([Chương 20](./chuong_20.md)), cấu trúc cây, bảng băm và độ phức tạp thuật toán ([Chương 25](./chuong_25.md), [Chương 29](./chuong_29.md), [Chương 30](./chuong_30.md)), nhật ký bất biến ([Chương 34](./chuong_34.md), [Chương 36](./chuong_36.md)) và kiểm thử biên ([Chương 55](./chuong_55.md)), đồng thời đặt viên gạch nền tảng trực tiếp cho mạng ngang hàng P2P Kademlia/BFT ([Chương 71](./chuong_71.md)), hợp đồng thông minh CosmWasm/Solana ([Chương 72](./chuong_72.md)), Ethereum Keccak-256 ([Chương 73](./chuong_73.md)) và cấu trúc vi mô thị trường AMM/MEV ([Chương 78](./chuong_78.md)). Các thuật ngữ song ngữ được chuẩn hóa nhất quán tại [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập:
- Tự cài đặt hàm băm SHA-256 theo chuẩn FIPS 180-4 và kiểm chứng đệm khối 512 bit.
- Dựng cây Merkle kèm bằng chứng gộp logarit và phân tích lỗ hổng nhân đôi nút lẻ.
- Thiết kế sổ cái UTXO chống tiêu hai lần và bảo toàn giá trị giao dịch trên chuỗi.
- Xây dựng tiêu đề khối, cơ chế đào Proof of Work và kiểm chứng bất đối xứng.
- Thực thi quy tắc chọn nhánh theo tổng công việc tích lũy và tái tổ chức chuỗi.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy tưởng tượng một ngôi làng nơi không ai muốn giao toàn quyền giữ sổ sách cho riêng một thủ quỹ duy nhất, vì bất kỳ ai giữ sổ một mình cũng có thể lén sửa số dư lúc nửa đêm. Cả làng quyết định tự tạo ra một **cuốn sổ cái công cộng sao chép ở mọi gia đình** và vận hành theo năm quy tắc cơ học đơn giản đến mức trẻ con cũng kiểm tra lại được.

```text
┌───────────────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG: CUỐN SỔ CÁI CỦA CẢ LÀNG — NƠI TOÁN HỌC THAY THẾ NGƯỜI THỦ QUỸ              │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                               │
│  1. HÀM BĂM (SHA-256) = DẤU VÂN TAY KHÔNG THỂ LÀM GIẢ CỦA MỘT TỜ GIẤY                         │
│     • Đưa cả trang sổ vào máy ép thủy lực toán học → thu được chuỗi 64 ký tự hex cố định.     │
│     • Sửa một dấu chấm hay thêm 1 đồng: toàn bộ ~50% số bit dấu vân tay nhảy loạn xạ!         │
│     • Đi xuôi mất vài micro-giây; đi ngược từ dấu vân tay về nội dung gốc là BẤT KHẢ THI.     │
│                                                                                               │
│  2. CHUỖI KHỐI (BLOCKCHAIN) = MỖI TRANG ĐÓNG DẤU LĂN TAY CỦA TRANG LIỀN TRƯỚC                 │
│     ┌────────────────────┐      ┌────────────────────┐      ┌────────────────────┐            │
│     │ Khối 0 (Thủy tổ)   │◄─────│ Khối 1             │◄─────│ Khối 2             │            │
│     │ prev: 0000...0000  │      │ prev: hash(Khối 0) │      │ prev: hash(Khối 1) │            │
│     └────────────────────┘      └────────────────────┘      └────────────────────┘            │
│     • Kẻ gian lén sửa Khối 0 → `hash(Khối 0)` đổi → Khối 1 và Khối 2 lập tức báo ĐỨT MẠCH!    │
│                                                                                               │
│  3. BẰNG CHỨNG CÔNG VIỆC (PoW) = ĐÓNG DẤU NIÊM PHONG BẰNG XỔ SỐ NĂNG LƯỢNG                    │
│     • Luật làng: trang mới chỉ hợp lệ nếu dấu vân tay bắt đầu bằng d số 0 liên tiếp.          │
│     • Thợ đào phải thử hàng nghìn/tỷ số `nonce` ngẫu nhiên để trúng 1 chữ ký đẹp.             │
│     • Người dân kiểm tra? Chỉ cần băm ĐÚNG 1 LẦN và đếm số số 0 ở đầu (`O(1)`).               │
│                                                                                               │
│  4. CÂY MERKLE = MỤC LỤC PHÂN TẦNG CHO NGƯỜI ĐỌC TRÊN ĐIỆN THOẠI                              │
│     • Khối có 1.048.576 giao dịch (~250 MB). Bạn chỉ muốn kiểm tra đúng giao dịch #500?       │
│     • Không cần tải 250 MB! Chỉ cần 20 mảnh băm "anh em" dọc đường lên gốc (640 byte)         │
│       cộng tờ bìa khối (80–84 byte) để tự tính ngược lên `merkle_root` trên tờ bìa!           │
│                                                                                               │
│  5. UTXO & TÁI TỔ CHỨC (REORG) = TỜ TIỀN ĐÃ XÉ & QUY TẮC NHÁNH NẶNG NHẤT                      │
│     • Tiền không phải con số trong tài khoản; ví là xấp TỜ TIỀN CHƯA TIÊU (`OutPoint`).       │
│     • Muốn trả 30 từ tờ 50: xé bỏ tờ 50 cũ, in 2 tờ mới (30 cho Bình, 15 trả An, 5 làm phí).  │
│     • Có 2 bản sổ rẽ nhánh? Làng luôn chọn nhánh tốn NHIỀU TỔNG CÔNG SỨC ĐÀO NHẤT — mọi trang │
│       ở nhánh thua lập tức bị gỡ khỏi lịch sử chính thống (vì vậy phải chờ 6 xác nhận!).      │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
```

Hình tượng ngôi làng cho thấy một sự thật thường bị hiểu nhầm về blockchain: **blockchain không "mã hóa" dữ liệu để giấu bí mật, mà ngược lại, nó dùng hàm băm và cấu trúc liên kết để công khai hóa khả năng kiểm chứng cho mọi người**. Sự an toàn không đến từ việc ngăn người ta đọc sổ cái, mà từ chỗ *bất kỳ ai đọc cũng có thể tự tính lại từ đầu mọi dấu vân tay, mọi tờ tiền đã tiêu và mọi công sức đào đã bỏ ra* chỉ bằng một chiếc máy tính cá nhân.

Tuy nhiên, phép ẩn dụ chỉ đưa chúng ta đi được nửa đường. Để biến ý tưởng trên thành mã Rust chạy ổn định và an toàn trước kẻ tấn công, ta phải đối diện với hàng loạt câu hỏi kỹ thuật gai góc mà phép ẩn dụ bỏ qua: điều gì xảy ra nếu thông điệp dài đúng `55` byte so với `56` byte khi đệm khối SHA-256? Tại sao một chuỗi `"An"` có thể nuốt mất số dư của `"Anh"` nếu tra cứu lỏng lẻo? Tại sao một nhánh rẽ dài `2` khối độ khó `8` lại *phải* thua một nhánh chỉ có `1` khối nhưng độ khó `10`? Hãy mổ xẻ từng lớp cơ chế bên dưới theo đúng kiến trúc của `code/ch70/src/main.rs`.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. SHA-256 (FIPS 180-4) từ nguyên lý bit, Đệm khối 512 bit & Chống Mở rộng Độ dài

Toàn bộ tòa nhà mật mã của chương này đứng trên một nền móng duy nhất: hàm băm **`sha256(data: &[u8]) -> Hash256`** được chuẩn hóa trong đặc tả **NIST FIPS 180-4**. Bên ngoài, hàm này nhận vào một lát cắt byte có độ dài bất kỳ và nén xuống đúng `32` byte (`256` bit), được bọc trong kiểu **Newtype** `pub struct Hash256(pub [u8; 32])` ([Chương 20](./chuong_20.md)) để trình biên dịch phân biệt rạch ròi mã băm với một mảng `[u8; 32]` vô danh thông thường.

Bên trong, SHA-256 không chứa bất kỳ phép toán siêu việt nào — nó là một **máy trạng thái nén khối 512 bit (64 byte) theo kiến trúc Merkle–Damgård**, chỉ sử dụng các phép toán bit cơ bản trên số nguyên không dấu 32 bit (`u32`): dịch phải (`>>`), xoay phải (`rotate_right`), phép đảo bit (`!`), phép hợp/giao/XOR (`|`, `&`, `^`), và phép cộng modulo $2^{32}$ (`.wrapping_add`).

Quy trình xử lý dữ liệu đi qua ba giai đoạn nghiêm ngặt:

1. **Khởi tạo trạng thái `h: [u32; 8]` và hằng số vòng `K: [u32; 64]`**:
   Tám từ khởi tạo `h[0..8]` không phải là con số ngẫu nhiên do tác giả tự bịa ra để giấu cửa hậu (*backdoor*), mà là **các hằng số "không có gì giấu trong tay áo" (*nothing-up-my-sleeve numbers*)**: lấy `32` bit đầu tiên phần thập phân của căn bậc hai của `8` số nguyên tố đầu tiên ($2, 3, 5, 7, 11, 13, 17, 19$). Ví dụ $\sqrt{2} \approx 1.41421356\ldots$, phần thập phân đổi sang hệ thập lục phân là `0x6a09e667`. Tương tự, `64` hằng số `K[0..63]` là `32` bit đầu phần thập phân của **căn bậc ba** của `64` số nguyên tố đầu tiên ($2, 3, 5, \ldots, 311$).
2. **Đệm chuẩn (*Padding*) thành bội số của `64` byte (`512` bit)**:
   Đây là nơi các cài đặt tự chế dễ sai nhất, vì phần đệm quyết định các khối cuối cùng được cắt thế nào. Với dữ liệu đầu vào dài $L$ byte (`bit_length = (data.len() as u64) * 8`):
   - Gắn thêm đúng **một byte `0x80`** (tương ứng bit `1` theo sau bởi `7` bit `0` ở cuối dòng dữ liệu).
   - Tiếp tục đẩy các byte `0x00` vào cuối cho đến khi độ dài mảng `m.len() % 64 == 56` (tức còn chừa đúng `8` byte cuối cùng của khối 64-byte hiện tại).
   - Nối thêm **`8` byte big-endian** biểu diễn `bit_length` (`&bit_length.to_be_bytes()`).

   Hãy quan sát ranh giới cực kỳ tinh tế ở mốc **`55` byte so với `56` byte**:
   - Nếu đầu vào dài **`55` byte**: sau khi thêm `0x80` sẽ thành **`56` byte**. Điều kiện `56 % 64 == 56` thỏa ngay lập tức! Vòng lặp đệm `0` chạy `0` lần, cộng `8` byte độ dài $\implies$ vừa khít **`64` byte (`1` khối duy nhất)**.
   - Nếu đầu vào dài **`56` byte**: sau khi thêm `0x80` sẽ thành **`57` byte**. Vì `57 > 56`, khối hiện tại không còn đủ `8` byte trống để chứa `bit_length`! Vòng lặp `while m.len() % 64 != 56` buộc phải bơm thêm **`63` byte `0x00`** để đẩy độ dài lên `120` byte (`120 % 64 == 56`), rồi gắn `8` byte độ dài $\implies$ phình thành **`128` byte (`2` khối nén)**!
   - Nếu đầu vào dài đúng **`64` byte**: thêm `0x80` thành `65`, bơm `55` byte `0x00` thành `120`, gắn `8` byte độ dài $\implies$ **`128` byte (`2` khối)**. Bất kỳ nhầm lẫn nào trong điều kiện dừng `!= 56` sẽ khiến băm của `"abc"` vẫn đúng nhưng băm của chuỗi `56` hoặc `64` byte sai hoàn toàn!

3. **Mở rộng lịch thông điệp `w: [u32; 64]` và `64` vòng nén Davies–Meyer**:
   Mỗi khối `64` byte được tách thành `16` từ `u32` big-endian (`w[0..16]`), sau đó mở rộng lên `64` từ bằng hai hàm trộn tuyến tính–xoay bit $\sigma_0$ và $\sigma_1$:
   $$\sigma_0(x) = \text{ROTR}^7(x) \oplus \text{ROTR}^{18}(x) \oplus (x \gg 3), \qquad \sigma_1(x) = \text{ROTR}^{17}(x) \oplus \text{ROTR}^{19}(x) \oplus (x \gg 10)$$
   $$w_i = \bigl(w_{i-16} + \sigma_0(w_{i-15}) + w_{i-7} + \sigma_1(w_{i-2})\bigr) \bmod 2^{32} \qquad (16 \le i < 64)$$
   Trong vòng lặp nén `64` bước trên `8` thanh ghi làm việc `(a, b, c, d, e, f, g, hh)`, ở mỗi bước $i$, hàm lựa chọn theo bit **Choice** $\text{Ch}(e, f, g) = (e \land f) \oplus (\neg e \land g)$ (dùng $e$ làm bit chọn giữa $f$ và $g$) và hàm đa số **Majority** $\text{Maj}(a, b, c) = (a \land b) \oplus (a \land c) \oplus (b \land c)$ (trả về bit xuất hiện ít nhất `2/3` lần) trộn phi tuyến các thanh ghi kết hợp cùng $\Sigma_1(e), \Sigma_0(a)$, hằng số vòng $K_i$ và từ lịch $w_i$. Kết thúc `64` vòng, cấu trúc **Davies–Meyer** cộng dồn ngược các thanh ghi tạm `[a..hh]` vào `h[0..8]` bằng `.wrapping_add(...)` — chính phép cộng ngược này biến hàm nén thành phép biến đổi một chiều không thể đảo ngược ngay cả khi biết khóa vòng $K_i$.

```text
SƠ ĐỒ BỘ NHỚ & DẤU VẾT THỰC THI `sha256(b"abc")` TRONG `code/ch70/src/main.rs`
───────────────────────────────────────────────────────────────────────────────────────────────

  STACK FRAME (`sha256`)                              HEAP (Buffer đệm `m: Vec<u8>`)
  ┌────────────────────────────────────────────┐      ┌─────────────────────────────────────────┐
  │ data: &[u8] ──► (ptr, len = 3)             │      │ ptr ──► [ 'a', 'b', 'c', 0x80,          │
  │ h: [u32; 8] = [0x6a09e667, ..., 0x5be0cd19]│      │           0x00, 0x00, ..., 0x00 (×52),  │
  │   (32 byte, đặt trực tiếp trên Stack)      │      │           0x00,00,00,00,00,00,00,0x18 ] │
  │ w: [u32; 64] (256 byte trên Stack)         │      │ len = 64 byte (512 bit), cap >= 64      │
  │   w[0] = 0x61626380 ("abc" + 0x80, BE!)    │      │ Độ dài bit = 3 × 8 = 24 = 0x00...0018   │
  │   w[1..14] = 0x00000000                    │      └─────────────────────────────────────────┘
  │   w[15] = 0x00000018 (24 bit!)             │                     │
  │   w[16..63] = σ₁ + w[i-7] + σ₀ + w[i-16]   │                     ▼
  │ (a..hh): 8 thanh ghi u32 cập nhật 64 vòng  │ ◄─────── MỌI PHÉP CỘNG DÙNG `.wrapping_add()`
  └────────────────────────────────────────────┘          (tràn 32-bit quay vòng mod 2^32,
                 │                                         KHÔNG BAO GIỜ panic ở chế độ debug!)
                 ▼
  KẾT QUẢ `Hash256([u8; 32])` (từ `h[i].to_be_bytes()`):
    ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad   (Khớp 100% FIPS 180-4!)
```

Tại sao `code/ch70/src/main.rs` định nghĩa thêm **`sha256d(data: &[u8]) = sha256(&sha256(data).0)`** thay vì dùng `sha256` đơn thuần cho cây Merkle, ID giao dịch và đầu khối? Bởi vì cấu trúc Merkle–Damgård kết thúc bằng cách xuất trực tiếp trạng thái nội bộ `h[0..8]` sau khối đệm cuối cùng. Nếu một giao thức xác thực tính $\text{MAC} = \text{SHA-256}(\text{secret} \parallel m)$ bằng một lượt băm duy nhất, bất kỳ ai biết $H_1 = \text{SHA-256}(\text{secret} \parallel m)$ và độ dài `secret || m` đều có thể nạp $H_1$ làm trạng thái khởi tạo mới và băm tiếp một phần nối thêm $\text{pad}(\text{secret} \parallel m) \parallel \text{evil}$ để tạo ra chữ ký hợp lệ cho thông điệp giả mà **không hề biết `secret`** — đó là **tấn công mở rộng độ dài (*length-extension attack*)**. Khi áp dụng `sha256d`, đầu ra của lượt đầu tiên bị đưa trở lại làm dữ liệu `32` byte cố định cho lượt thứ hai (`sha256`), xóa sạch mọi khả năng nối tiếp trạng thái từ bên ngoài (và trong [Chương 73](./chuong_73.md), bạn sẽ thấy họ hàng **Keccak-256 / SHA-3** giải quyết vấn đề này từ gốc bằng cấu trúc bọt biển *Sponge* có phần dung lượng ẩn *capacity* không bao giờ lộ ra ngoài).

Một thuộc tính đo lường được khác của SHA-256 là **hiệu ứng tuyết lở (*avalanche effect*)**: khi lật đúng `1` bit ở đầu vào (`"block"` so với `"blocj"`, hoặc cặp `[i, 0]` và `[i, 1]`), mỗi bit trong `256` bit đầu ra hoạt động gần như đồng xu cân đối độc lập với xác suất đổi là $p = 0.5$. Theo phân phối nhị thức $B(256, 0.5)$, kỳ vọng số bit khác nhau là $\mu = 128$ bit với độ lệch chuẩn $\sigma = \sqrt{256 \times 0.5 \times 0.5} = 8$ bit — điều mà bài kiểm thử `avalanche_flips_about_half_the_bits` trong `code/ch70/src/main.rs` xác minh trực tiếp trên `64` mẫu thử nghiệm.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự dự đoán kết quả trước khi mở phần phân tích cho ba tình huống kỹ thuật liên quan trực tiếp đến `sha256` và `sha256d`:

1. Giả sử một lập trình viên quên sử dụng `.wrapping_add(...)` trong vòng nén `64` bước của SHA-256 và thay bằng toán tử `+` thông thường trên `u32`. Điều gì xảy ra khi chạy `cargo test -p ch70` (chế độ `debug`) so với `cargo test --release -p ch70` (chế độ `release`)?
2. Bạn truyền vào `sha256` một lát cắt dài đúng `119` byte. Sau giai đoạn đệm chuẩn FIPS 180-4, mảng `m` sẽ dài bao nhiêu byte và vòng lặp `for block in m.chunks(64)` chạy bao nhiêu lần? Còn nếu truyền vào `120` byte thì sao?
3. Nếu một hàm băm thay đổi phần chuyển đổi cuối cùng từ `v.to_be_bytes()` sang `v.to_le_bytes()`, tính chất tuyết lở (avalanche) gần `128/256` bit có còn đúng không, và điều gì sẽ hỏng ngay lập tức?

- **Phân tích**:
  1. Ở chế độ `debug` (`cargo test`), Rust chèn kiểm tra tràn số nguyên khi chạy (*runtime overflow checks*), nên ngay tại vòng cộng đầu tiên vượt $2^{32} - 1$, chương trình lập tức **`panic!` với thông báo `attempt to add with overflow`**! Ngược lại, ở chế độ `--release`, Rust tắt kiểm tra tràn số và thực hiện phép cộng quay vòng hai bù (*two's-complement wrapping*) khớp với đặc tả SHA-256 — tạo ra một lỗi "debug hỏng, release chạy" cực kỳ khó chịu ([Chương 03](./chuong_03.md)). Dùng `.wrapping_add` bắt buộc ngữ nghĩa modulo $2^{32}$ tường minh trên mọi cấu hình biên dịch.
  2. Với `119` byte: thêm `0x80` thành `120` byte. Ta kiểm tra $120 \bmod 64 = 56$ — khớp ngay điều kiện dừng! Gắn thêm `8` byte độ dài `bit_length` cho tổng độ dài đúng **`128` byte (`2` khối 64-byte)**. Ngược lại, với `120` byte: thêm `0x80` thành `121` byte ($121 \bmod 64 = 57 \ne 56$), nên vòng lặp đệm `0` phải đẩy thêm `63` byte `0x00` lên thành `184` byte ($184 \bmod 64 = 56$), cộng `8` byte độ dài thành **`192` byte (`3` khối 64-byte)**.
  3. Tính chất tuyết lở ($\approx 50\%$ bit đổi) **vẫn giữ nguyên**, vì việc đảo thứ tự `4` byte trong từng từ `u32` chỉ là một hoán vị vị trí cố định trên đầu ra. Tuy nhiên, hàm băm đó **lệch chuẩn FIPS 180-4**: toàn bộ các vector kiểm thử chuẩn (`e3b0c442...`, `ba7816bf...`) sẽ không khớp, và nút mạng của bạn sẽ sinh ra mã băm khối khác biệt hoàn toàn với phần còn lại của mạng Bitcoin (Bitcoin chỉ đảo thứ tự hiển thị hex cuối cùng trong giao diện RPC chứ lõi `sha256` vẫn dùng big-endian chuẩn).
</details>

---

### 2. Cây Merkle, Bằng chứng Gộp $O(\log_2 n)$ & Bẫy Lỗ hổng Nhân đôi Lá Lẻ (`CVE-2012-2459`)

Một khối Bitcoin thực tế có thể chứa vài nghìn giao dịch (hoặc giả định một hệ thống lưu trữ `1.048.576` giao dịch, chiếm khoảng `250 MB` dữ liệu thô). Nếu một chiếc ví chạy trên điện thoại thông minh muốn kiểm chứng câu hỏi: *"Giao dịch chuyển tiền của tôi đã thực sự được đóng gói vào khối #840.000 hay chưa?"*, việc bắt chiếc điện thoại phải tải toàn bộ `250 MB` thân khối cho mỗi khối mới sẽ giết chết băng thông và bộ nhớ di động.

**Cây Merkle** giải quyết bài toán chứng thực thành viên (*membership proof*) bằng cách gộp toàn bộ danh sách mã băm giao dịch ở tầng đáy (`layers[0]`) lên một mã băm đại diện duy nhất ở đỉnh là **`merkle_root`** thông qua hàm băm ghép cặp `sha256d(left || right)`. Khi đặt `merkle_root` vào trong phần đầu khối (`BlockHeader`), chỉ cần tải phần đầu khối siêu nhẹ (`80` byte theo chuẩn Bitcoin hoặc `84` byte tuần tự hóa trong `ch70`), bất kỳ thiết bị nhẹ (**SPV — *Simplified Payment Verification***) nào cũng có thể xác minh giao dịch thuộc khối thông qua một **bằng chứng gộp (*inclusion proof* / `Vec<ProofStep>`)** chỉ dài $\lceil \log_2 n \rceil$ bước.

Hãy theo dõi chính xác cách `MerkleTree` trong `code/ch70/src/main.rs` dựng cây và kiểm chứng cho một khối gồm `8` lá (`0..8`), cụ thể là lá số `#3`:

```text
CẤU TRÚC `MerkleTree` (`8` LÁ) & HÀNH TRÌNH BẰNG CHỨNG GỘP `prove(3)` / `verify(L3, proof, root)`
───────────────────────────────────────────────────────────────────────────────────────────────

  Tầng 3 (Root):                   [ R0 ] = sha256d(N0 || N1)
                                   /    \
  Tầng 2:                    [ N0 ]      [ N1 ]   ◄── Bước 3: `is_right = true`  → ghép `sibling = N1`
                             /    \      /    \       (N0 là nhánh trái của R0, idx = 0 chẵn)
  Tầng 1:                [H01]   [H23]  ...   ... ◄── Bước 2: `is_right = false` → ghép `sibling = H01`
                         /   \   /   \                (H23 là nhánh phải của N0, idx = 1 lẻ)
  Tầng 0 (Leaves):      L0   L1 L2  [L3] ...  L7  ◄── Bước 1: `is_right = false` → ghép `sibling = L2`
                                                      (L3 là nhánh phải của H23, idx = 3 lẻ)

  ► `proof` trả về bởi `tree.prove(3)` CHỈ GỒM 3 `ProofStep` (3 × 32 = 96 byte):
     [ ProofStep { sibling_hash: L2,  is_right: false },   // Tầng 0: sha256d(L2 || L3)  = H23
       ProofStep { sibling_hash: H01, is_right: false },   // Tầng 1: sha256d(H01 || H23) = N0
       ProofStep { sibling_hash: N1,  is_right: true  } ]  // Tầng 2: sha256d(N0 || N1)  = R0

  ► Mở rộng lên 1.048.576 giao dịch (2^20 lá):
     • Toàn bộ thân khối: ~250 MB.
     • Bằng chứng Merkle (`20` ProofStep): 20 × 32 = 640 byte!
     • Cộng 80 byte header (chuẩn Bitcoin): chỉ 720 byte → nén hơn 350.000 lần băng thông!
```

Nhìn kỹ cấu trúc `ProofStep { sibling_hash: Hash256, is_right: bool }` trong `code/ch70/src/main.rs`:
- Khi xây cây ở `MerkleTree::build`, mỗi tầng dùng `below.chunks(2)` và cấp phát `Vec::with_capacity(below.len().div_ceil(2))`. Nếu số phần tử ở tầng đó là lẻ, cặp cuối cùng chỉ có `1` phần tử (`pair.len() == 1`), nên biểu thức `*pair.get(1).unwrap_or(&pair[0])` **nhân đôi nút cuối lên làm anh em của chính nó**.
- Khi sinh bằng chứng ở `prove(mut index: usize)`, tại mỗi tầng trừ tầng gốc (`&self.layers[..self.layers.len() - 1]`), chỉ số anh em được tính là `index + 1` nếu `index.is_multiple_of(2)` (nút hiện tại nằm bên trái, do đó anh em nằm **bên phải**, `is_right = true`) hoặc `index - 1` nếu `index` lẻ (`is_right = false`). Nếu `index` là phần tử cuối cùng của một tầng có độ dài lẻ, `layer.get(index + 1)` trả về `None` và `.unwrap_or(&layer[index])` tự động lấy chính `layer[index]` làm `sibling_hash` — đối xứng tuyệt đối với bước dựng cây! Sau mỗi tầng, `index /= 2` đưa chỉ số lên nút cha.
- Tại hàm `MerkleTree::verify(leaves: Hash256, proof: &[ProofStep], root: Hash256) -> bool`: hàm hoàn toàn **vô trạng thái (*stateless*)** và **không cần giữ bất kỳ mảng `layers` nào trong RAM**. Nó chỉ duyệt `proof` từ dưới lên, nối `current || sibling` nếu `b.is_right` hoặc `sibling || current` nếu `!b.is_right`, băm bằng `sha256d` và so sánh kết quả cuối cùng với `root`. Lưu ý đặc biệt cho trường hợp biên `1` lá duy nhất (`[L0]`): `layers` chỉ có `1` tầng `[[L0]]`, vòng lặp `prove(0)` không chạy lần nào (`proof = []`), và `verify(L0, &[], root)` trực tiếp kiểm tra `L0 == root`!

Thế nhưng, chính lựa chọn "nhân đôi nút cuối khi số lượng lẻ" — vốn được Bitcoin Core sử dụng từ những ngày đầu và được tái hiện trung thực trong `code/ch70/src/main.rs` — lại ẩn chứa lỗ hổng bảo mật nổi tiếng **`CVE-2012-2459`**:

```text
MINH HỌA VA CHẠM MERKLE `CVE-2012-2459` KHI NHÂN ĐÔI LÁ LẺ
───────────────────────────────────────────────────────────────────────────────────────────────

  Cây hợp lệ (3 giao dịch: [A, B, C]):              Cây giả mạo (4 giao dịch: [A, B, C, C]):
             R = sha256d(HAB || HCC)                            R' = sha256d(HAB || HCC)
                /              \                                   /              \
      HAB = sha256d(A||B)   HCC = sha256d(C||C)          HAB = sha256d(A||B)   HCC = sha256d(C||C)
         /       \                /                      /       \                /      \
        A         B              C (tự ghép với C!)     A         B              C        C

  ► Kết quả: `R == R'` tuyệt đối trên từng bit, mặc dù hai danh sách lá khác hẳn nhau!
```

Hệ quả thực tế của `CVE-2012-2459` rất nghiêm trọng trong mạng ngang hàng ([Chương 71](./chuong_71.md)): nếu kẻ tấn công giữ nguyên `BlockHeader` hợp lệ của một khối vừa được đào xong (có `3` giao dịch `[A, B, C]`), nhân đôi giao dịch cuối trong thân khối thành `[A, B, C, C]` rồi phát tán khối biến dị đó sang nút nạn nhân, mã băm tiêu đề khối (`block.id()`) không hề thay đổi! Khi nút nạn nhân phát hiện khối biến dị chứa giao dịch trùng lặp và đánh dấu `block.id()` vào bộ nhớ đệm "khối đã bị từ chối vĩnh viễn", nó sẽ từ chối luôn cả khối `[A, B, C]` hợp lệ về sau — dẫn tới tách nhánh mạng ngoài ý muốn! Trong các hệ thống hiện đại như **Certificate Transparency (RFC 6962)**, kỹ sư khắc phục triệt để lỗ hổng này bằng hai biện pháp: (1) gắn tiền tố tách miền (*domain separation*) `0x00` trước khi băm nút lá và `0x01` trước khi băm nút trong (chặn luôn tấn công cây bậc hai giả mạo nút trong thành lá), và (2) **đẩy thẳng nút lẻ lên tầng trên mà không nhân đôi** thay vì ghép nó với chính nó.

---

### 3. Mô hình UTXO vs Tài khoản, Khử Mơ hồ Tuần tự hóa & Chặn Tiêu Hai Lần

Phần lớn lập trình viên khi mới viết hệ thống sổ cái sẽ tự nhiên nghĩ đến mô hình **Tài khoản / Số dư (*Account / Balance Model*)**: một bảng `HashMap<String, u64>` lưu `balances["An"] = 50`, chuyển `30` cho Bình thì trừ `30` ở An và cộng `30` ở Bình. Ethereum sử dụng mô hình này ([Chương 73](./chuong_73.md)) vì nó thuận tiện cho hợp đồng thông minh có trạng thái biến đổi phức tạp. Trái lại, Bitcoin và crate `ch70` chọn một kiến trúc hoàn toàn khác: **mô hình UTXO (*Unspent Transaction Output* — Đầu ra giao dịch chưa tiêu)**.

| Tiêu chí thiết kế | Mô hình Tài khoản / Số dư (Ethereum) | Mô hình UTXO (Bitcoin & `ch70`) |
|---|---|---|
| **Đơn vị trạng thái cốt lõi** | Bản ghi số dư + `nonce` cho mỗi địa chỉ | Tập các "tờ tiền" chưa tiêu `HashMap<OutPoint, Output>` |
| **Cách thức tiêu tiền** | Giảm số dư nguồn, tăng số dư đích tại chỗ (*in-place*) | Tiêu hủy hoàn toàn các `OutPoint` đầu vào, đúc ra các `Output` mới (gồm cả **tiền thối** trả về chính mình) |
| **Chống phát lại / tiêu lặp** | Cần trường `nonce` tăng tuần tự bắt buộc trên từng tài khoản | **Tự nhiên**: mỗi `OutPoint` chỉ tồn tại tối đa `1` lần trong `UtxoSet`; xóa xong là hết! |
| **Khả năng kiểm chứng song song** | Hạn chế: hai giao dịch từ cùng một tài khoản tranh chấp khóa ghi vào cùng `balance` và `nonce` | **Cao**: hai giao dịch tiêu các `OutPoint` rời nhau hoàn toàn độc lập, kiểm chứng song song không xung đột |
| **Kích thước trạng thái toàn cục** | Phải giữ bản ghi cho mọi tài khoản còn số dư khác 0 mãi mãi | Chỉ cần giữ các `Output` chưa tiêu; giao dịch cũ đã tiêu hoàn toàn bị gạch khỏi RAM |

Trong `code/ch70/src/main.rs`, mô hình UTXO được biểu diễn bằng bốn cấu trúc dữ liệu tối giản nhưng khóa chặt mọi bất biến:

- **`OutPoint { pub transaction_id: Hash256, pub index: u32 }`**: Định danh duy nhất một "tờ tiền" trên toàn lịch sử chuỗi khối, tương tự khóa chính tổng hợp `(txid, vout)` trong Bitcoin Core. Vì dẫn xuất `Copy, Clone, PartialEq, Eq, Hash`, `OutPoint` làm khóa cực nhanh cho `HashMap` và `HashSet` mà không cần cấp phát Heap.
- **`Output { pub value: u64, pub owner: String }`**: Mệnh giá và người thụ hưởng của tờ tiền mới được đúc.
- **`Transaction { pub input: Vec<OutPoint>, pub output: Vec<Output>, pub coinbase_height: Option<u64> }`**: Một giao dịch hợp lệ phá hủy toàn bộ các `OutPoint` nằm trong `input` và sinh ra danh sách các `Output` mới đánh số từ `0`.
  - Hai chi tiết bảo mật cực kỳ quan trọng nằm trong `Transaction::id()`:
    1. **Nhúng `coinbase_height` (`BIP34`)**: Giao dịch tạo tiền thưởng (`Transaction::coinbase`) không có đầu vào (`input.is_empty()`), nên nếu không đưa chiều cao khối vào hàm băm thì hai khối khác nhau trả thưởng `50` cho cùng thợ đào `"An"` sẽ cho ra **cùng một `txid`**, dẫn tới va chạm `OutPoint` trong `HashMap` và ghi đè mất tiền thưởng khối trước (lỗi `BIP30` lịch sử của Bitcoin). Đưa `coinbase_height: Some(height)` vào hàm băm bảo đảm mọi coinbase ở các khối khác nhau có mã định danh phân biệt.
    2. **Ghi độ dài trước chuỗi `owner` (*Length-Prefixed Canonical Serialization*)**: Ở dòng 281 của `code/ch70/src/main.rs`, trước khi ghi các byte tên chủ sở hữu `owner`, hàm ghi trước `4` byte big-endian độ dài `(d.owner.len() as u32).to_be_bytes()`. Nếu bỏ qua bước này và chỉ nối thẳng chuỗi, hai giao dịch khác hẳn nhau — một giao dịch có chuỗi owner `"ab"` và phần nối liền kề bắt đầu bằng `"c"`, so với giao dịch có `"a"` và `"bc"` — có thể tạo ra cùng một dãy byte đầu vào cho `sha256d`, phá vỡ tính đơn ánh của hàm băm định danh!
- **`UtxoSet { pub outputs: HashMap<OutPoint, Output> }`**: Toàn bộ trạng thái tài sản hợp lệ của hệ thống tại một thời điểm trên chuỗi. Hàm `balance(&self, owner: &str)` lọc theo so khớp tuyệt đối `d.owner == owner` (tránh lỗi dùng `starts_with` làm `"An"` nuốt mất toàn bộ tiền của `"Anh"`!).

Quá trình xác thực một giao dịch trong `UtxoSet::check(&self, tx: &Transaction, spent_in_block: &HashSet<OutPoint>) -> Result<u64, TransactionError>` thể hiện rõ ranh giới **kiểm tra chỉ-đọc trước khi biến đổi trạng thái**:

1. Từ chối giao dịch rỗng đầu ra (`tx.output.is_empty()` $\implies$ `TransactionError::NoOutputs`).
2. Nếu là coinbase (`tx.is_coinbase()`), trả về phí `0` (tổng mức thưởng thực tế được `Chain::add_block` kiểm soát ở tầng khối bằng bất biến `claimed <= block_reward + total_fees`).
3. Với giao dịch thường, duy trì tập cục bộ `seen_in_tx: HashSet<OutPoint>` song song với tập toàn khối `spent_in_block`. Một đầu vào `input_ref` chỉ cần nằm trong `spent_in_block` (tiêu lại tờ tiền mà giao dịch trước trong cùng khối vừa tiêu) **hoặc** đã có trong `seen_in_tx` (tiêu lặp chính một tờ tiền hai lần ngay trong mảng `tx.input` của một giao dịch!) lập tức bị chặn bằng `Err(TransactionError::DoubleSpend(*input_ref))`.
4. Tra cứu `self.outputs.get(input_ref)`: thiếu $\implies$ `UnknownInput`. Nếu tồn tại, cộng dồn `total_in` và kiểm tra bảo toàn giá trị `total_out <= total_in` (`SpendsMoreThanReceives` nếu chi vượt thu). Phần dư `total_in - total_out` chính là **phí giao dịch** mà thợ đào được phép cộng thêm vào phần thưởng coinbase của khối đó!

> **Phạm vi mô hình hóa của `code/ch70/src/main.rs`**: Để cô lập hoàn toàn cấu trúc dữ liệu sổ cái và máy trạng thái đồng thuận mà không phụ thuộc thư viện mật mã đường cong elliptic ngoài (`secp256k1`), crate `ch70` biểu diễn quyền sở hữu bằng trường `owner: String` và bỏ qua bước kiểm tra chữ ký số (`ECDSA`/`Schnorr` `scriptSig`/`witness`) cũng như quy tắc khóa `100` khối trưởng thành cho coinbase (`coinbase maturity`). Trong một mạng lưới mở thật sự, bất kỳ ai cũng không thể tiêu UTXO của `"An"` nếu không kèm chữ ký hợp lệ tương ứng khóa công khai của `"An"` — phần xác thực chữ ký và giao thức mạng ngang hàng được mở rộng tiếp ở [Chương 71](./chuong_71.md) và [Chương 73](./chuong_73.md).

```text
VẾT QUYỀN SỞ HỮU & MƯỢN [R W O] TRONG `UtxoSet::check`, `apply` & `Chain::utxo_at`
───────────────────────────────────────────────────────────────────────────────────────────────

  1. KIỂM TRA CHỈ-ĐỌC TRÊN KHỐI ĐANG XÁC THỰC (`Chain::add_block`):
     let utxo = self.utxo_at(prev);    // Sinh bản chụp UtxoSet riêng trên Heap tại khối cha `prev`
                                       // (Tự động hồi phát từ genesis -> prev: O(height × tx))
     for tx in &block.transactions {
         // `&utxo` mượn BẤT BIẾN [R - -]; `&spent` mượn BẤT BIẾN [R - -]
         // Hợp đồng: `check()` KHÔNG BAO GIỜ làm bẩn `utxo` nếu `tx` ở cuối khối bị lỗi!
         let fee = utxo.check(tx, &spent)?;
         for input_ref in &tx.input {
             spent.insert(*input_ref); // `OutPoint` là `Copy` → sao chép 36 byte nhẹ nhàng
         }
     }

  2. CẬP NHẬT TRẠNG THÁI KHI PHÁT LẠI (`UtxoSet::apply(&mut self, tx: &Transaction)`):
     [TRƯỚC] utxo.outputs = { (coinbase_An, 0): Output(50, "An") }
                 │
                 ├──► remove( &(coinbase_An, 0) )         ──► Tờ 50 cũ của An bị XÓA VĨNH VIỄN!
                 └──► insert( &(tx.id(), 0), Output(30, "Binh") )
                      insert( &(tx.id(), 1), Output(15, "An") )
                 │                                        (5 đơn vị còn lại chảy vào fee thợ đào!)
                 ▼
     [SAU]   utxo.outputs = { (tx.id(), 0): Output(30, "Binh"),
                              (tx.id(), 1): Output(15, "An") }

  3. ĐÁNH ĐỔI KIẾN TRÚC LƯU TRỮ:
     • `ch70` chọn `utxo_at(tip)` phát lại từ gốc: mã cực ngắn, không bao giờ lệch bộ nhớ đệm khi reorg!
     • Bitcoin Core dùng bộ nhớ đệm tăng dần (`CCoinsViewCache`) + tệp hoàn tác (`rev*.dat` undo logs)
       để đạt `O(tx)` khi nối khối mới, và hoàn ngược chính xác từng giao dịch khi xảy ra reorg.
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba câu hỏi tinh tế về mô hình UTXO và tuần tự hóa giao dịch trong `code/ch70/src/main.rs`:

1. An có đúng `1` tờ UTXO trị giá `50`. Trong cùng một khối, An ký hai giao dịch hợp lệ riêng rẽ: `tx_a` gửi `40` cho Bình (tiêu tờ `50`), và `tx_b` gửi `40` cho Cường (cũng tiêu chính tờ `50` đó). Khi gọi `utxo.check(&tx_a, &spent)` rồi `utxo.check(&tx_b, &spent)` liên tiếp mà **không** cập nhật `spent` giữa hai lần gọi, điều gì xảy ra? Và tại sao trong `Chain::add_block` điều này bị chặn đứng?
2. Xét một giao dịch `tx` không dùng bất kỳ đầu vào nào (`tx.input = vec![]`) nhưng gán `coinbase_height: None` và tạo ra `Output { value: 50, owner: "Hacker" }`, rồi chèn vào vị trí thứ hai trong một khối đã có sẵn `1` giao dịch coinbase hợp lệ ở vị trí đầu. `UtxoSet::check` sẽ xử lý `tx` thế nào, và tầng nào bắt giữ được gian lận này?
3. Giả sử bạn muốn mở rộng `Transaction::id()` để hỗ trợ `10` đầu vào và `10` đầu ra, tại sao việc không ghi trước số lượng phần tử (`input.len()`, `output.len()`) có thể tạo ra rủi ro mơ hồ tuần tự hóa nếu người khác sửa cấu trúc bản ghi?

- **Phân tích**:
  1. Nếu không cập nhật `spent` sau `tx_a`, hàm `utxo.check(&tx_b, &spent)` sẽ nhìn thấy tờ `50` vẫn nguyên vẹn trong `utxo.outputs` và cho **`tx_b` hợp lệ** (`Ok(10)`), khiến khối cho phép An chi tiêu `80` từ tờ `50`! Chính vì `utxo.check` nhận `&self` (chỉ đọc, không xóa khỏi `utxo`), vòng lặp trong `Chain::add_block` bắt buộc phải chèn mọi `input_ref` vừa kiểm tra xong vào `spent: HashSet<OutPoint>` ngay sau mỗi `tx`, nhờ vậy `tx_b` lập tức vấp `spent_in_block.contains(input_ref)` và trả về `Err(TransactionError::DoubleSpend(...))`.
  2. Vì `Transaction::is_coinbase()` kiểm tra `self.input.is_empty()`, hàm `UtxoSet::check` xem `tx` như một coinbase và trả về `Ok(0)`! Tuy nhiên, ngay ở tầng `Chain::add_block` (dòng 522–529), bộ đếm `coinbase_count = block.transactions.iter().filter(|g| g.is_coinbase()).count()` phát hiện `coinbase_count == 2 > 1` và từ chối cả khối bằng **`Err(BlockError::MoreThanOneCoinbase)`**! Hơn nữa, ngay cả khi khối chỉ có `1` giao dịch rỗng đầu vào mà thợ đào đòi `1_000_000` xu, bước kiểm tra `claimed > self.block_reward + total_fees` sẽ chặn ngay bằng `BlockError::CoinbaseOverpays`.
  3. Không có thẻ phân tách số lượng phần tử (*count prefix*) giữa mảng `input` (`36` byte mỗi phần tử) và mảng `output`, nếu một biến thể giao dịch không có trường ngăn cách cố định về kích thước giữa hai danh sách, ranh giới nơi kết thúc `input` và bắt đầu `output` có thể bị diễn giải nhập nhằng. Chuẩn Bitcoin Core tuần tự hóa mọi vector bằng số nguyên độ dài thay đổi (`CompactSize` / `VarInt`) ngay trước mảng `tx_in` và `tx_out`, kết hợp tiền tố độ dài cho từng script để đảm bảo ánh xạ 1–1 (*injective serialization*) tuyệt đối từ cấu trúc dữ liệu sang mảng byte trước khi băm.
</details>

---

### 4. Khối, Bằng chứng Công việc (PoW) & Tái tổ chức Chuỗi theo Tổng Công việc

Khi các giao dịch đã có định danh và quy tắc UTXO hợp lệ, làm thế nào để hệ thống đóng gói chúng thành một lịch sử không thể viết lại? Câu trả lời nằm ở cặp cấu trúc `BlockHeader` và `Block` cùng bộ máy đồng thuận `Chain`.

Trong `code/ch70/src/main.rs`, tiêu đề khối `BlockHeader` gom `5` trường cốt lõi và tuần tự hóa thành **`84` byte** liên tiếp (`32` byte `prev_block_hash` + `32` byte `merkle_root` + `8` byte `timestamp` + `4` byte `difficulty` + `8` byte `nonce`, cấp phát đệm `with_capacity(88)`), khác nhẹ với `80` byte chuẩn Bitcoin Core (`4` byte version + `32` byte prev + `32` byte merkle + `4` byte time + `4` byte `nBits` + `4` byte nonce). Tuy nhiên, nguyên lý toán học của **Bằng chứng công việc (*Proof of Work — PoW*)** hoàn toàn giống nhau:

- **Đào khối (`Block::mine`)**: Thử tuần tự từng giá trị `nonce` từ `0` đến `max_tries`, tính lại `sha256d` của `BlockHeader` ở mỗi bước cho tới khi số bit `0` dẫn đầu của mã băm (`leading_zero_bits()`) đạt ít nhất `difficulty` bit.
- **Bản chất xác suất (Phân phối Hình học)**: Vì đầu ra của `sha256d` phân bố đều giả ngẫu nhiên trên không gian $2^{256}$, xác suất một `nonce` ngẫu nhiên có ít nhất $d$ bit `0` liên tiếp ở đầu là:
  $$P(\text{hit}) = 2^{-d}, \qquad \mathbb{E}[\text{tries}] = 2^d$$
  Mỗi khi tăng `difficulty` thêm đúng **`1` bit**, công sức tính toán **kỳ vọng tăng gấp đôi** ($2^8 = 256$, $2^{12} = 4.096$, $2^{16} = 65.536$). Vì đây là quá trình thử độc lập theo phân phối hình học, độ lệch chuẩn bằng xấp xỉ chính giá trị trung bình ($\sigma \approx 2^d$) — nghĩa là một lần chạy cụ thể ở độ khó `16` bit có thể may mắn tìm thấy `nonce` chỉ sau `14.154` lần thử (như khi bạn chạy `cargo run -p ch70`), hoặc xui xẻo mất hơn `150.000` lần thử, nhưng tổng công sức trung bình trên nhiều khối hội tụ chính xác về $2^d$.
- **Bất đối xứng Tìm–Kiểm (*Search vs Verification Asymmetry*)**: Thợ đào phải đốt hàng nghìn đến hàng tỷ tỷ phép băm (trên mạng Bitcoin thực tế ở độ khó ~78–80 bit, toàn mạng lưới thực hiện khoảng $10^{20}$ phép băm mỗi giây!), trong khi bất kỳ nút mạng hay chiếc điện thoại nào cũng chỉ tốn **đúng `1` phép `sha256d`** (`meets_difficulty()`) để xác thực khối hợp lệ.

Khi một khối mới được gửi tới `Chain::add_block(&mut self, block: Block) -> Result<bool, BlockError>`, chuỗi kiểm tra bắt buộc đi qua tuần tự `7` cổng gác nghiêm ngặt:
1. `UnknownParent`: Khối cha `prev_block_hash` phải đã nằm trong `self.blocks`.
2. `BelowDifficulty`: `block.id().leading_zero_bits() >= block.header.difficulty`.
3. `WrongMerkleRoot`: Tự tính lại `block.recompute_merkle_root()` từ toàn bộ giao dịch trong thân khối và đối chiếu với `block.header.merkle_root` — chặn đứng âm mưu thay ruột giao dịch mà giữ nguyên tiêu đề khối đã đào.
4. `TimestampWentBackwards`: Dấu thời gian `block.header.timestamp >= prev_block.header.timestamp`.
5. `MoreThanOneCoinbase`: Đếm số giao dịch rỗng đầu vào (`is_coinbase()`), tuyệt đối không quá `1`.
6. `TransactionError`: Tái dựng tập `utxo = self.utxo_at(prev)`, duyệt qua từng giao dịch để phát hiện `DoubleSpend`, `UnknownInput`, `SpendsMoreThanReceives` và tích lũy `total_fees`.
7. `CoinbaseOverpays`: Phần thưởng nhận về trong coinbase không được vượt quá `self.block_reward + total_fees` dù chỉ `1` đơn vị.

Điểm sáng kiến trúc quan trọng nhất trong `Chain` nằm ở **Quy tắc Chọn nhánh (*Fork Choice Rule*)**. Sách giáo khoa phổ thông hay nói vắn tắt *"chuỗi dài nhất thắng"*, nhưng nói chính xác về kỹ thuật thì câu đó **sai**. Quy tắc thực sự của Bitcoin (Satoshi gọi là *chain with the greatest proof-of-work invested*) là **nhánh có tổng công việc tích lũy lớn nhất thắng (*Heaviest Chain Rule*)**:

```text
QUY TẮC CHỌN NHÁNH THEO TỔNG CÔNG VIỆC & TÁI TỔ CHỨC CHUỖI (`Chain::add_block`)
───────────────────────────────────────────────────────────────────────────────────────────────

  Khối thủy tổ `G` (diff=8, work = 2^8 = 256)
     │
     ├──► Nhánh An:    [A1 (diff=8, w=512)] ──► [A2 (diff=8, w=768)]   ◄── `tip` ban đầu (`h=2, w=768`)
     │                                                                      Số dư An = 100
     │
     └──► Nhánh Rival: [R1 (diff=8, w=512)]                            ──► add_block: 512 <= 768 → Ok(false)
                           │                                                (`tip` GIỮ NGUYÊN là A2!)
                           ▼
                       [R2 (diff=8, w=768)]                            ──► add_block: 768 == 768 → Ok(false)
                           │                                                (HÒA ĐIỂM: KHÔNG ĐỔI ĐỈNH!)
                           ▼
                       [R3 (diff=8, w=1024)]                           ──► add_block: 1024 > 768 → Ok(true)!
                                                                           ⚡ TÁI TỔ CHỨC (REORG)!
                                                                           • `self.tip` chuyển sang R3 (`h=3`)
                                                                           • Số dư An = 0; Số dư Rival = 150!
                                                                           • A1, A2 VẪN NẰM TRONG `self.blocks`
                                                                             nhưng thuộc nhánh mồ côi!

  TẠI SAO DÙNG `w > self.work[&self.tip]` (DẤU LỚN HƠN NGHIÊM NGẶT `>`, KHÔNG PHẢI `>=`)?
  • Nếu dùng `>=`, khi hai khối hòa công việc thay phiên nhau tới, các nút sẽ lật đỉnh qua lại
    vô ích (oscillation) và tạo điều kiện cho kẻ tấn công gây nhiễu đồng thuận miễn phí.
  • Tổng công việc được tích lũy bằng `u128` (`1u128 << difficulty`), tránh tràn số `u64` khi
    độ khó vượt 64 bit như trên mạng Bitcoin thật!
```

Tại sao các sàn giao dịch và người bán hàng lại đòi **chờ `6` xác nhận** trước khi giao hàng giá trị lớn? Hãy xem bài toán xác suất phá hoại kiểu *Gambler's Ruin* mà Satoshi phân tích trong bài báo gốc năm 2008: giả sử một kẻ tấn công kiểm soát tỷ lệ sức mạnh tính toán $q < 0.5$ của toàn mạng (còn phe trung thực chiếm $p = 1 - q > 0.5$). Xác suất kẻ tấn công bắt kịp và lật ngược một giao dịch đã chôn sâu $z$ khối giảm theo hàm mũ $(q / p)^z$. Nếu $q = 0.1$ ($10\%$ tổng hashrate toàn cầu): tại $z = 0$ xác suất lật là $100\%$, tại $z = 1$ còn $\approx 20\%$, nhưng tới **$z = 6$ xác nhận thì xác suất tái tổ chức thành công rơi xuống dưới $0.024\%$** ($\approx 2.4 \times 10^{-4}$)! Mỗi khối mới đắp lên trên giao dịch của bạn đóng vai trò như một bức tường năng lượng bổ sung buộc kẻ tấn công phải vượt qua bằng chi phí vật lý thật.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy suy luận ba tình huống về độ khó, lựa chọn nhánh và tái tổ chức chuỗi:

1. Nhánh chính `A` có `4` khối sau khối thủy tổ, mỗi khối có độ khó `8` bit. Kẻ tấn công `B` đào bí mật một nhánh rẽ thẳng từ khối thủy tổ chỉ gồm `2` khối, nhưng cả `2` khối của `B` đều có độ khó `10` bit. Khi `B` tung nhánh `2` khối đó lên mạng (giả sử giao thức chấp nhận thay đổi độ khó từng khối), nhánh nào thắng theo công thức `Chain::work` của `ch70`?
2. Trong hàm `Chain::mine_on`, tại sao tác giả thiết kế hàm nhận tham số `parent: Hash256` tường minh thay vì cho người gọi tạm gán `chain.tip = fork_parent` rồi gọi `chain.mine_new_block(...)`?
3. Khi xảy ra tái tổ chức chuỗi từ nhánh `A1 -> A2` sang nhánh `R1 -> R2 -> R3`, một giao dịch `tx_alice` trước đó từng được xác nhận trong `A2` sẽ đi đâu? Có phải tiền của người nhận biến mất vĩnh viễn không?

- **Phân tích**:
  1. **Nhánh `B` thắng** mặc dù ngắn hơn một nửa về số lượng khối (`height = 2` vs `height = 4`)! Tính công việc mỗi khối trên `A`: $2^8 = 256$, tổng `4` khối tăng thêm $4 \times 256 = 1.024$. Công việc mỗi khối trên `B`: $2^{10} = 1.024$, tổng `2` khối tăng thêm $2 \times 1.024 = \mathbf{2.048} > 1.024$. Đây chính là minh họa trực diện nhất cho quy tắc **tổng công việc lớn nhất (*Heaviest Chain*), không phải chuỗi nhiều khối nhất** — nếu chọn theo chiều cao, kẻ tấn công chỉ cần hạ độ khó thật thấp để spam hàng nghìn khối rác dài ngoằng nhằm chiếm đỉnh!
  2. Nếu cho phép sửa trực tiếp `chain.tip = fork_parent`, bất biến lõi của `Chain` — *"self.tip luôn trỏ tới khối có tổng công việc cao nhất từng thấy"* — lập tức bị phá vỡ! Hơn nữa, nếu `mine_on` trả về `None` hoặc có khối mới đi tới đúng lúc đó, hàm `add_block` sẽ so sánh `w > self.work[&self.tip]` trên một `self.tip` sai lệch, dẫn tới chọn nhánh hỗn loạn. Truyền `parent` tường minh giữ `Chain` bất biến khi đào nhánh thử nghiệm.
  3. Khối `A1` và `A2` không bị xóa khỏi `self.blocks` (chúng trở thành khối thuộc nhánh mồ côi / *stale branch*), nhưng **giao dịch `tx_alice` biến mất khỏi `utxo_at(chain.tip)`** — tức là trên sổ cái chính thống hiện tại, giao dịch đó coi như *chưa từng được xác nhận*. Nếu `tx_alice` vẫn hợp lệ trên tập UTXO của nhánh `R1 -> R2 -> R3` (nghĩa là đầu vào của nó chưa bị một giao dịch khác của kẻ tấn công trong `R1..R3` tiêu mất trước đó), các nút mạng sẽ đưa `tx_alice` trở lại **hàng đợi chờ (*mempool*)** để được đóng gói vào khối `R4` kế tiếp. Ngược lại, nếu kẻ tấn công đã cố tình tiêu chính UTXO đó cho bản thân trong `R2`, `tx_alice` trở thành vô hiệu (`UnknownInput` / `DoubleSpend`) — hoàn tất một vụ tấn công tiêu hai lần!
</details>

---

### 5. Đối chiếu Liên ngôn ngữ (`C/C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Cùng một bài toán xây dựng hạt nhân blockchain — cài đặt SHA-256 bit-level, tuần tự hóa giao dịch, quản trị UTXO và tái tổ chức chuỗi — nhưng mỗi ngôn ngữ lập trình hệ thống hay kịch bản lại để lộ một nhóm rủi ro đặc trưng khi đưa vào môi trường sản xuất:

| Khía cạnh kỹ thuật | `C / C++` (Bitcoin Core) | `Python` (Prototype / Nghiên cứu) | `Go` (geth / btcd) | `Rust 2024` (`ch70` / Reth / Zebra) |
|---|---|---|---|---|
| **Số học tràn bit SHA-256 (`mod 2³²`)** | Dùng `uint32_t` không dấu quay vòng theo chuẩn; **nhưng** vô tình chạm phép cộng có dấu `int32_t` sẽ kích hoạt **Hành vi Không xác định (*UB*)** và bị trình biên dịch tối ưu hóa xóa sạch! | Số nguyên `int` có độ chính xác vô hạn: **không tự tràn `32` bit!** Mọi phép cộng và dịch trái SHA-256 phải gắn tay `& 0xFFFFFFFF` khắp nơi, cực dễ sót và rất chậm. | `uint32` quay vòng im lặng modulo $2^{32}$, nhưng dễ vô tình trộn `int` (có dấu, phụ thuộc kiến trúc 32/64 bit) nếu không ép kiểu cẩn thận. | `.wrapping_add()` bắt buộc diễn đạt phép cộng modulo $2^{32}$ **tường minh**; phép `+` mặc định dừng ngay bằng panic ở debug nếu quên. |
| **An toàn Kiểu Băm & Tuần tự hóa Byte** | Dùng mảng `uint8_t[32]` hoặc `uint256` dễ trộn lẫn con trỏ thô; đọc quá biên buffer gói tin mạng từng gây ra nhiều lỗ hổng `CVE` nghiêm trọng (như DoS / tràn bộ đệm). | `bytes` và `str` phân biệt rõ, nhưng truyền nhầm chuỗi hex (`64` ký tự) vào chỗ cần `bytes` (`32` byte) chỉ nổ ở runtime; thiếu kiểm tra kiểu tĩnh mặc định. | `type Hash256 [32]byte` tách kiểu tốt ở compile-time, nhưng `slice` dùng chung backing array (`append` ngoài ý muốn) có thể làm hỏng dữ liệu khối đang chia sẻ. | **Newtype `Hash256([u8; 32])`** (`Copy, Eq, Hash`) tách biệt ở thời gian biên dịch chi phí `0` byte; truy cập lát cắt luôn kiểm tra biên hoặc dùng `copy_from_slice` an toàn. |
| **Sở hữu & Mượn trạng thái UTXO / Chain** | Dễ mắc lỗi *Use-After-Free* hoặc *Iterator Invalidation* khi vừa duyệt bản đồ `UTXO` vừa chèn/xóa phần tử cùng lúc (`std::unordered_map` rehash!). | Quản lý qua bộ đếm tham chiếu + GC: không *UAF*, nhưng vừa duyệt `dict` vừa sửa `dict` nổ `RuntimeError` lúc chạy, và thiếu kiểm tra tĩnh hàm đọc vs ghi. | GC bảo vệ con trỏ, nhưng chia sẻ `*UtxoSet` qua goroutine thiếu khóa đồng bộ (`sync.RWMutex`) dễ tạo *Data Race* làm hỏng số dư âm thầm. | **Borrow Checker (`&UtxoSet` vs `&mut UtxoSet`)**: `check(&self)` cấm biến đổi UTXO lúc kiểm tra; không thể vừa giữ tham chiếu `prev_block` vừa đột biến `self.blocks` (`E0502`). |
| **Hiệu năng Đào & Xác thực Khối** | Cực nhanh (tối ưu hóa SIMD/SHA-NI trực tiếp); kiểm soát hoàn toàn cấp phát bộ nhớ và cache CPU. | Chậm hơn `100×–500×` ở vòng lặp `64` vòng SHA-256 thuần Python; phải gọi thư viện C bên dưới (`hashlib`). | Tốc độ tốt nhờ biên dịch mã máy, nhưng độ trễ đuôi (*tail latency*) có thể bị gián đoạn khi GC quét hàng triệu bản ghi `UTXO` trong RAM. | **Tốc độ ngang C++ (`0` GC pause)**, `#![forbid(unsafe_code)]`, hoàn toàn tất định và chạy mượt cả trên WebAssembly (`wasm32-wasip1`). |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng phép cộng `+` thường hoặc ép kiểu ngầm thay cho `.wrapping_add()` trong mật mã học**:
   - ❌ **Đối mẫu**: Viết `a + b + c` trong hàm nén SHA-256 với suy nghĩ "`u32` nào cũng tự quay vòng giống C". Khi chạy `cargo test`, chương trình sập ngay với `attempt to add with overflow`; đến khi phát hành `--release`, hành vi đổi ngược âm thầm.
   - ✅ **Chuẩn mực**: Dùng `.wrapping_add(...)` và `.rotate_right(...)` nhất quán cho mọi phép toán modulo $2^{32}$, biểu diễn rõ ý đồ toán học của chuẩn FIPS 180-4 trên mọi hồ sơ biên dịch.
2. **Dùng `[u8; 32]` hoặc `String` hex trần cho mọi mã băm, giao dịch và khối**:
   - ❌ **Đối mẫu**: Truyền `[u8; 32]` chung cho cả `merkle_root`, `prev_block_hash` và `tx_id`, khiến một lỗi hoán đổi thứ tự hai tham số trong hàm `Chain::mine_on` biên dịch trơn tru nhưng tạo ra khối vô nghĩa.
   - ✅ **Chuẩn mực**: Bọc vào Newtype `Hash256([u8; 32])` dẫn xuất `Copy, Eq, Hash, PartialOrd, Ord` (và tách xa hơn nữa bằng các Newtype riêng `BlockId`, `TxId`, `MerkleRoot` trong hệ thống lớn), để trình biên dịch bắt nhầm lẫn ở `E0308` ngay trước khi chạy.
3. **Tuần tự hóa ghép chuỗi trần và tra cứu số dư bằng tiền tố**:
   - ❌ **Đối mẫu**: Nối thẳng `v.extend_from_slice(owner.as_bytes())` khi tính `tx.id()` (gây nhập nhằng ranh giới giữa `("ab", "c")` và `("a", "bc")`), hoặc lọc chủ sở hữu bằng `owner.starts_with(name)` làm trùng tài sản người khác.
   - ✅ **Chuẩn mực**: Luôn ghi tiền tố độ dài big-endian trước mọi trường dữ liệu biến thiên kích thước (`(owner.len() as u32).to_be_bytes()`) để đảm bảo ánh xạ tuần tự hóa đơn ánh, và dùng so khớp chính xác `d.owner == owner`.
4. **Kiểm tra giao dịch và thay đổi `UtxoSet` lẫn lộn trong một hàm, hoặc giữ khóa nhánh mặc định**:
   - ❌ **Đối mẫu**: Vừa duyệt các giao dịch trong khối vừa gọi `utxo.apply(tx)` trực tiếp lên trạng thái chính của chuỗi — nếu giao dịch cuối khối bị lỗi `CoinbaseOverpays`, trạng thái UTXO trước đó đã bị làm bẩn và rất khó khôi phục.
   - ✅ **Chuẩn mực**: Tách pha đọc-kiểm-tra thuần túy `UtxoSet::check(&self, tx, &spent)` (chỉ mượn `&self`) khỏi pha áp dụng `UtxoSet::apply(&mut self, tx)`, và yêu cầu hàm đào nhánh phụ `mine_on(parent, ...)` nhận rõ `parent` để giữ vững bất biến đỉnh chuỗi.
5. **So sánh nhánh bằng chiều cao khối (`height`) hoặc đổi đỉnh khi hòa điểm (`>=`)**:
   - ❌ **Đối mẫu**: Viết `if new_height >= self.tip_height()` để quyết định tái tổ chức — mở đường cho kẻ tấn công tạo chuỗi dài bằng khối dễ hoặc làm mạng lưới lật qua lật lại liên tục mỗi khi có hai khối hòa công việc.
   - ✅ **Chuẩn mực**: Tích lũy công việc bằng số nguyên lớn `u128` (`1u128 << difficulty`) và chỉ cập nhật `self.tip` khi **`w > self.work[&self.tip]`** (lớn hơn nghiêm ngặt, hòa thì giữ nguyên nhánh thấy trước).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ toàn bộ hơn một nghìn dòng mã nguồn vào một khối khổng lồ khó nuốt, năm thí nghiệm dưới đây tách riêng năm tầng kỹ thuật cốt lõi của Chương 70 thành năm chương trình Rust 2024 thuần `std` độc lập, ngắn gọn, tự biên dịch và chạy được ngay để bạn quan sát từng cơ chế trên thực tế.

### Thí nghiệm 1: SHA-256 Từ Nguyên lý Bit, Biên Đệm `55/56/64` Byte & Hiệu ứng Tuyết lở

Thí nghiệm đầu tiên cài đặt lõi hàm nén SHA-256 gọn gàng, kiểm chứng chuỗi rỗng `""`, chuỗi `"abc"`, đúng ranh giới chuyển từ `1` khối sang `2` khối tại mốc `55` so với `56` byte, và đo trực tiếp hiệu ứng tuyết lở gần `50%` bit khi đổi đúng `1` ký tự đầu vào.

```rust
const K_INIT: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
    0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];
const K_ROUND: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn pad_sha256(data: &[u8]) -> Vec<u8> {
    let mut m = data.to_vec();
    let bits = (data.len() as u64) * 8;
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&bits.to_be_bytes());
    m
}

fn sha256_raw(data: &[u8]) -> [u8; 32] {
    let mut h = K_INIT;
    let padded = pad_sha256(data);
    for blk in padded.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([blk[i * 4], blk[i * 4 + 1], blk[i * 4 + 2], blk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K_ROUND[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn to_hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    assert_eq!(pad_sha256(&[b'a'; 55]).len(), 64, "55 byte phải vừa khít 1 khối 64 byte");
    assert_eq!(pad_sha256(&[b'a'; 56]).len(), 128, "56 byte phải nhảy lên 2 khối 128 byte");
    assert_eq!(
        to_hex(&sha256_raw(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        to_hex(&sha256_raw(&[b'a'; 56])),
        "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
    );

    let d1 = sha256_raw(b"block");
    let d2 = sha256_raw(b"blocj");
    let flipped: u32 = d1.iter().zip(d2.iter()).map(|(x, y)| (x ^ y).count_ones()).sum();
    assert!((96..=160).contains(&flipped));
    println!("Thí nghiệm 1 OK: chuẩn FIPS 180-4, ranh giới 55/56 byte và hiệu ứng tuyết lở ({flipped}/256 bit đổi)!");
}
```

### Thí nghiệm 2: Cây Merkle, Bằng chứng Gộp $O(\log_2 n)$ & Tái hiện Va chạm `CVE-2012-2459`

Thí nghiệm thứ hai dựng một cây Merkle hoàn chỉnh dùng `sha256d` rút gọn (sử dụng hàm băm đơn giản hóa FNV-1a/trộn 256 bit hoặc hàm băm kép tự tạo 64-bit để giữ đoạn thí nghiệm cực ngắn dưới `70` dòng), chứng minh độ dài bằng chứng của `1024` lá chỉ đúng `10` bước, và trực tiếp chứng minh `[A, B, C]` với `[A, B, C, C]` cho cùng một gốc Merkle khi nhân đôi nút lẻ!

```rust
fn toy_hash256(data: &[u8]) -> [u8; 32] {
    // Hàm băm trộn xác định gọn nhẹ phục vụ minh họa cấu trúc Cây Merkle độc lập
    let mut state = [0x6a09e667u32, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                     0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    for (idx, &byte) in data.iter().enumerate() {
        let lane = idx % 8;
        state[lane] = state[lane].rotate_left(5).wrapping_add(byte as u32 ^ 0x9e3779b9);
        let next = (lane + 1) % 8;
        state[next] ^= state[lane].rotate_right(11).wrapping_mul(0x85ebca6b);
    }
    for r in 0..8 {
        let prev = state[(r + 7) % 8];
        state[r] = state[r].wrapping_add(prev.rotate_right(7)).wrapping_mul(0xc2b2ae35);
    }
    let mut out = [0u8; 32];
    for (i, w) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
    }
    out
}

fn hash_pair(left: [u8; 32], right: [u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 64];
    buf[..32].copy_from_slice(&left);
    buf[32..].copy_from_slice(&right);
    toy_hash256(&buf)
}

#[derive(Clone, Copy)]
struct Step { sibling: [u8; 32], is_right: bool }

fn build_tree(leaves: &[[u8; 32]]) -> Vec<Vec<[u8; 32]>> {
    let mut layers = vec![leaves.to_vec()];
    while layers.last().unwrap().len() > 1 {
        let cur = layers.last().unwrap();
        let next = cur.chunks(2).map(|p| hash_pair(p[0], *p.get(1).unwrap_or(&p[0]))).collect();
        layers.push(next);
    }
    layers
}

fn prove(layers: &[Vec<[u8; 32]>], mut idx: usize) -> Vec<Step> {
    layers[..layers.len() - 1].iter().map(|layer| {
        let is_right = idx.is_multiple_of(2);
        let sib_idx = if is_right { idx + 1 } else { idx - 1 };
        let sibling = *layer.get(sib_idx).unwrap_or(&layer[idx]);
        idx /= 2;
        Step { sibling, is_right }
    }).collect()
}

fn verify(mut cur: [u8; 32], proof: &[Step], root: [u8; 32]) -> bool {
    for s in proof {
        cur = if s.is_right { hash_pair(cur, s.sibling) } else { hash_pair(s.sibling, cur) };
    }
    cur == root
}

fn main() {
    let leaves: Vec<[u8; 32]> = (0..1024u32).map(|i| toy_hash256(&i.to_be_bytes())).collect();
    let tree = build_tree(&leaves);
    let root = tree.last().unwrap()[0];
    let proof = prove(&tree, 500);
    assert_eq!(proof.len(), 10, "1024 lá → đúng 10 bước bằng chứng");
    assert!(verify(leaves[500], &proof, root));
    assert!(!verify(toy_hash256(b"forged"), &proof, root));

    // Tái hiện lỗi CVE-2012-2459: [A, B, C] và [A, B, C, C] cho cùng một gốc!
    let (a, b, c) = (toy_hash256(b"txA"), toy_hash256(b"txB"), toy_hash256(b"txC"));
    let root_3 = build_tree(&[a, b, c]).last().unwrap()[0];
    let root_4_dup = build_tree(&[a, b, c, c]).last().unwrap()[0];
    assert_eq!(root_3, root_4_dup, "CVE-2012-2459: nhân đôi nút lẻ tạo va chạm gốc!");
    println!("Thí nghiệm 2 OK: bằng chứng 10 bước cho 1024 lá & tái hiện va chạm CVE-2012-2459!");
}
```

### Thí nghiệm 3: Sổ cái UTXO, Tuần tự hóa Có Độ dài & Chặn Tiêu Hai Lần

Thí nghiệm thứ ba minh họa thiết kế sổ cái UTXO: chứng minh tại sao tiền tố độ dài `owner.len()` ngăn chặn va chạm giữa `("ab", "c")` và `("a", "bc")`, kiểm tra hai lớp chống tiêu hai lần (`seen_in_tx` nội bộ giao dịch và `spent_in_block` liên giao dịch), và xác nhận tổng tiền trong sổ cái giảm đúng bằng phí giao dịch.

```rust
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct OutPoint { txid: u64, index: u32 }

#[derive(Clone, Debug)]
struct Output { value: u64, owner: String }

struct Tx { inputs: Vec<OutPoint>, outputs: Vec<Output>, coinbase_height: Option<u64> }

impl Tx {
    fn canonical_id(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mix = |acc: &mut u64, bytes: &[u8]| {
            for &b in bytes { *acc = (*acc ^ b as u64).wrapping_mul(0x100000001b3); }
        };
        if let Some(ht) = self.coinbase_height { mix(&mut h, &ht.to_be_bytes()); }
        for inp in &self.inputs {
            mix(&mut h, &inp.txid.to_be_bytes());
            mix(&mut h, &inp.index.to_be_bytes());
        }
        for out in &self.outputs {
            mix(&mut h, &out.value.to_be_bytes());
            mix(&mut h, &(out.owner.len() as u32).to_be_bytes()); // Chặn va chạm ("ab","c") vs ("a","bc")
            mix(&mut h, out.owner.as_bytes());
        }
        h
    }
}

#[derive(Default)]
struct UtxoLedger { map: HashMap<OutPoint, Output> }

impl UtxoLedger {
    fn check(&self, tx: &Tx, spent_in_block: &HashSet<OutPoint>) -> Result<u64, &'static str> {
        if tx.outputs.is_empty() { return Err("khong co dau ra"); }
        if tx.inputs.is_empty() { return Ok(0); } // coinbase
        let mut seen = HashSet::new();
        let mut total_in = 0u64;
        for inp in &tx.inputs {
            if spent_in_block.contains(inp) || !seen.insert(*inp) {
                return Err("tieu hai lan");
            }
            let out = self.map.get(inp).ok_or("khong tim thay UTXO")?;
            total_in += out.value;
        }
        let total_out: u64 = tx.outputs.iter().map(|o| o.value).sum();
        if total_out > total_in { return Err("chi vuot thu"); }
        Ok(total_in - total_out)
    }

    fn apply(&mut self, tx: &Tx) {
        for inp in &tx.inputs { self.map.remove(inp); }
        let id = tx.canonical_id();
        for (i, o) in tx.outputs.iter().enumerate() {
            self.map.insert(OutPoint { txid: id, index: i as u32 }, o.clone());
        }
    }
}

fn main() {
    let mut ledger = UtxoLedger::default();
    let cb1 = Tx { inputs: vec![], outputs: vec![Output { value: 50, owner: "An".into() }], coinbase_height: Some(1) };
    let cb2 = Tx { inputs: vec![], outputs: vec![Output { value: 50, owner: "An".into() }], coinbase_height: Some(2) };
    assert_ne!(cb1.canonical_id(), cb2.canonical_id(), "BIP34: chiều cao khối làm coinbase khác mã");
    ledger.apply(&cb1);

    let op = OutPoint { txid: cb1.canonical_id(), index: 0 };
    let spend = Tx {
        inputs: vec![op],
        outputs: vec![Output { value: 30, owner: "Binh".into() }, Output { value: 15, owner: "An".into() }],
        coinbase_height: None,
    };
    let mut spent = HashSet::new();
    let fee = ledger.check(&spend, &spent).unwrap();
    assert_eq!(fee, 5);
    spent.insert(op);

    // Thử tiêu lại trong cùng giao dịch và khác giao dịch trong cùng khối
    let intra_dup = Tx { inputs: vec![op, op], outputs: vec![Output { value: 100, owner: "An".into() }], coinbase_height: None };
    assert_eq!(ledger.check(&intra_dup, &HashSet::new()), Err("tieu hai lan"));
    assert_eq!(ledger.check(&spend, &spent), Err("tieu hai lan"));

    ledger.apply(&spend);
    let total_supply: u64 = ledger.map.values().map(|o| o.value).sum();
    assert_eq!(total_supply, 45, "50 đầu vào trừ 5 phí = 45 còn lại trong UTXO");
    println!("Thí nghiệm 3 OK: BIP34, bảo toàn giá trị (phí={fee}) và chặn tiêu hai lần 2 lớp!");
}
```

### Thí nghiệm 4: Tiêu đề Khối, Bằng chứng Công việc (PoW) & Độ khó Tăng Theo Hàm Mũ

Thí nghiệm thứ tư chứng minh tính bất đối xứng tìm–kiểm của Bằng chứng công việc: mô phỏng tiêu đề khối, hàm đếm bit `0` dẫn đầu trên từng byte, và thực hiện đào thực tế qua các ngưỡng độ khó tăng dần (`4`, `8`, `10` bit) rồi phá hỏng bằng chứng chỉ bằng cách dịch `nonce` đi `1` đơn vị.

```rust
fn header_hash(prev: u64, merkle: u64, difficulty: u32, nonce: u64) -> [u8; 32] {
    // Bộ trộn SplitMix64 mở rộng thành 256 bit xác định để quan sát phân phối bit 0 dẫn đầu
    let mut z = prev ^ merkle.rotate_left(13) ^ ((difficulty as u64) << 32) ^ nonce.wrapping_mul(0x9e3779b97f4a7c15);
    let mut out = [0u8; 32];
    for chunk in out.chunks_mut(8) {
        z = z.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = z;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        x ^= x >> 31;
        chunk.copy_from_slice(&x.to_be_bytes());
    }
    out
}

fn leading_zeros(digest: &[u8; 32]) -> u32 {
    let mut n = 0;
    for &b in digest {
        if b == 0 { n += 8; } else { return n + b.leading_zeros(); }
    }
    n
}

fn mine(prev: u64, merkle: u64, difficulty: u32, max_tries: u64) -> Option<(u64, [u8; 32])> {
    for nonce in 0..max_tries {
        let h = header_hash(prev, merkle, difficulty, nonce);
        if leading_zeros(&h) >= difficulty {
            return Some((nonce, h));
        }
    }
    None
}

fn main() {
    for diff in [4u32, 8, 10] {
        let (nonce, digest) = mine(0x1122, 0x3344, diff, 1 << 20).expect("phải tìm được nonce");
        assert!(leading_zeros(&digest) >= diff);
        let tampered = header_hash(0x1122, 0x3344, diff, nonce.wrapping_add(1));
        assert_ne!(tampered, digest);
        println!("Độ khó {:>2} bit (kỳ vọng ~{:>4} lần thử) → tìm thấy tại nonce = {}", diff, 1u64 << diff, nonce);
    }
    assert_eq!(leading_zeros(&[0u8; 32]), 256);
    println!("Thí nghiệm 4 OK: chi phí PoW tăng theo hàm mũ nhưng kiểm chứng chỉ tốn 1 phép băm!");
}
```

### Thí nghiệm 5: Rẽ nhánh Chuỗi Khối & Tái tổ chức Theo Tổng Công việc (Ngắn Nhưng Nặng Hơn Thắng)

Thí nghiệm cuối cùng xây dựng một đồ thị nhánh chuỗi thu gọn (`MiniChain`) để kiểm chứng trực tiếp điểm cốt lõi hay bị hiểu sai nhất: **một nhánh chỉ dài `1` khối nhưng độ khó `10` bit (`work += 1024`) sẽ đánh bại và tái tổ chức một nhánh dài `2` khối có độ khó `8` bit (`work += 512`)**, còn hai nhánh hòa điểm công việc thì luôn giữ nguyên đỉnh cũ để chống dao động mạng!

```rust
use std::collections::HashMap;

#[derive(Clone)]
struct MiniBlock { id: u64, prev: u64, difficulty: u32, miner: &'static str }

struct MiniChain {
    blocks: HashMap<u64, MiniBlock>,
    work: HashMap<u64, u128>,
    height: HashMap<u64, u64>,
    tip: u64,
}

impl MiniChain {
    fn new() -> Self {
        let mut blocks = HashMap::new();
        let mut work = HashMap::new();
        let mut height = HashMap::new();
        blocks.insert(0, MiniBlock { id: 0, prev: 0, difficulty: 8, miner: "genesis" });
        work.insert(0, 1u128 << 8);
        height.insert(0, 0);
        Self { blocks, work, height, tip: 0 }
    }

    fn add(&mut self, b: MiniBlock) -> Result<bool, &'static str> {
        if !self.blocks.contains_key(&b.prev) { return Err("khong thay khoi cha"); }
        let new_work = self.work[&b.prev] + (1u128 << b.difficulty);
        let new_height = self.height[&b.prev] + 1;
        let id = b.id;
        self.blocks.insert(id, b);
        self.work.insert(id, new_work);
        self.height.insert(id, new_height);
        // Luật cốt lõi: tổng công việc LỚN HƠN NGHIÊM NGẶT mới chiếm đỉnh!
        if new_work > self.work[&self.tip] {
            self.tip = id;
            return Ok(true);
        }
        Ok(false)
    }

    fn active_miners(&self) -> Vec<&'static str> {
        let mut cur = self.tip;
        let mut out = Vec::new();
        while cur != 0 {
            let blk = &self.blocks[&cur];
            out.push(blk.miner);
            cur = blk.prev;
        }
        out.reverse();
        out
    }
}

fn main() {
    let mut c = MiniChain::new();
    assert_eq!(c.add(MiniBlock { id: 1, prev: 0, difficulty: 8, miner: "An" }), Ok(true));
    assert_eq!(c.add(MiniBlock { id: 2, prev: 1, difficulty: 8, miner: "An" }), Ok(true));
    assert_eq!(c.tip, 2); // height=2, work = 256 + 256 + 256 = 768

    // Nhánh rẽ hòa điểm (height=2, work=768) → KHÔNG lật được đỉnh của An!
    assert_eq!(c.add(MiniBlock { id: 10, prev: 0, difficulty: 8, miner: "Binh" }), Ok(false));
    assert_eq!(c.add(MiniBlock { id: 11, prev: 10, difficulty: 8, miner: "Binh" }), Ok(false));
    assert_eq!(c.tip, 2);

    // Nhánh rẽ chỉ dài 1 khối từ gốc nhưng độ khó 10 bit (work = 256 + 1024 = 1280 > 768) → TÁI TỔ CHỨC!
    assert_eq!(c.add(MiniBlock { id: 99, prev: 0, difficulty: 10, miner: "Rival" }), Ok(true));
    assert_eq!(c.tip, 99);
    assert_eq!(c.height[&c.tip], 1, "nhánh 1 khối thắng nhánh 2 khối vì công việc cao hơn!");
    assert_eq!(c.active_miners(), vec!["Rival"]);
    println!("Thí nghiệm 5 OK: chứng minh nhánh ít khối hơn vẫn tái tổ chức nếu tổng công việc lớn hơn!");
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch70/src/main.rs](./code/ch70/src/main.rs))**: Triển khai đầy đủ cả năm tầng (`SHA-256 FIPS 180-4`, `MerkleTree` có bằng chứng gộp, `UtxoSet` với `OutPoint`/`Transaction`, `BlockHeader`/`Block::mine` Proof of Work, và `Chain` hỗ trợ tái tổ chức nhánh tự động) bằng **Rust 2024 thuần `std`**, `#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, và **`28` bài kiểm thử đơn vị tất định** bao phủ toàn bộ vector FIPS 180-4, biên đệm `55/56/64` byte, hiệu ứng tuyết lở, bằng chứng logarit `1024` lá, chống tiêu hai lần và tái tổ chức chuỗi. Chạy trực tiếp từ thư mục `code/` bằng `cargo run -p ch70` và `cargo test -p ch70` (hoặc kiểm chứng độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `code/ch70/src/main.rs` & Bất biến Kỹ thuật

Toàn bộ crate `ch70` được tổ chức theo `5` phần tuần tự không vòng lặp phụ thuộc:

1. **Phần 1 — Hàm băm mật mã `SHA-256` (`K`, `Hash256`, `sha256`, `sha256d`)**:
   - `Hash256(pub [u8; 32])` cung cấp hằng số `Hash256::ZERO`, hiển thị hệ thập lục phân `.hex()` / `.short()`, và `.leading_zero_bits()`.
   - `sha256` thực hiện đệm bit chuẩn FIPS 180-4 (`0x80`, đệm `0` tới `56 mod 64`, nối độ dài 64-bit big-endian), mở rộng `w[0..64]`, và `64` vòng nén dùng `.wrapping_add()`.
   - `sha256d` băm kép ngăn chặn tấn công mở rộng độ dài trên kiến trúc Merkle–Damgård.
2. **Phần 2 — Cây Merkle (`ProofStep`, `MerkleTree`)**:
   - `MerkleTree::build` xử lý cả mảng rỗng (`Hash256::ZERO`), `1` lá (không cần bước chứng minh nào), và tầng có số lượng nút lẻ (nhân đôi nút cuối — nơi bài học lịch sử `CVE-2012-2459` xuất hiện).
   - `prove(index)` sinh đường đi gồm $\lceil \log_2 n \rceil$ bước `ProofStep { sibling_hash, is_right }`, còn `verify(leaf, proof, root)` kiểm chứng vô trạng thái chỉ với `leaf`, `proof`, và `root`.
3. **Phần 3 — Mô hình UTXO (`OutPoint`, `Output`, `Transaction`, `UtxoSet`, `TransactionError`)**:
   - `Transaction::id()` gắn tiền tố độ dài `4` byte big-endian trước `owner` và nhúng `coinbase_height` (kiểu BIP34) để đảm bảo mọi giao dịch khác nhau tạo ra mã định danh khác nhau.
   - `UtxoSet::check` kiểm tra tính hợp lệ chỉ-đọc (phát hiện `NoOutputs`, `DoubleSpend` nội bộ giao dịch qua `seen_in_tx` lẫn liên giao dịch qua `spent_in_block`, `UnknownInput`, `SpendsMoreThanReceives`) và trả về phần phí thợ đào; `UtxoSet::apply` tiêu hủy đầu vào cũ và đúc đầu ra mới; `UtxoSet::balance` so khớp chính xác tên chủ sở hữu.
4. **Phần 4 — Khối & Bằng chứng Công việc (`BlockHeader`, `Block`)**:
   - `BlockHeader::id()` tuần tự hóa `prev_block_hash`, `merkle_root`, `timestamp`, `difficulty`, và `nonce` thành `84` byte big-endian rồi băm qua `sha256d`.
   - `Block::mine(max_tries)` thử từng `nonce` cho đến khi `meets_difficulty()` đạt ít nhất `difficulty` bit `0` dẫn đầu.
5. **Phần 5 — Chuỗi khối & Tái tổ chức (`BlockError`, `Chain`)**:
   - Lưu trữ toàn bộ khối theo đồ thị cây phân nhánh (`blocks`, `height`, `work: HashMap<Hash256, u128>`) cùng con trỏ `tip` tới đỉnh có tổng công việc cao nhất.
   - `utxo_at(tip)` tái dựng tập UTXO bằng cách lần ngược về khối thủy tổ và phát lại theo chiều xuôi.
   - `add_block` thực thi đủ `7` lớp kiểm tra tiêu đề + giao dịch + trần thưởng coinbase (`block_reward + total_fees`) và cập nhật `self.tip` **duy nhất khi `w > self.work[&self.tip]`**; `mine_on(parent, ...)` cho phép xây dựng nhánh thử nghiệm từ bất kỳ khối cha nào mà không phá vỡ bất biến đỉnh chuỗi.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (Compiler Error Guide)

Khi tự cài đặt các cấu trúc mật mã, sổ cái UTXO và đồ thị nhánh chuỗi bằng Rust 2024, bạn sẽ thường xuyên gặp năm lỗi biên dịch kinh điển sau của `rustc` — mỗi mã lỗi đều phản ánh một vi phạm ranh giới kiểu, sở hữu hoặc mượn tham chiếu trong kiến trúc blockchain:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân trong kiến trúc Blockchain | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0369** | ``binary operation `==` cannot be applied to type `&TxError` `` | Dẫn xuất `#[derive(PartialEq)]` trên `BlockError` bao bọc `TransactionError`, nhưng lại quên gắn `PartialEq` cho kiểu lỗi con bên trong. | Bổ sung `#[derive(PartialEq)]` (hoặc `#[derive(Debug, Clone, PartialEq, Eq)]`) cho mọi kiểu lỗi lồng nhau. |
| **E0308** | ``expected `Hash256`, found `[u8; 32]` `` | So sánh hoặc truyền trực tiếp mảng byte thô `[u8; 32]` vào hàm yêu cầu Newtype `Hash256` (như `merkle_root` hoặc `prev_block_hash`). | Bọc tường minh bằng `Hash256(raw_bytes)` hoặc trả về `Hash256` từ hàm băm để giữ vững rào cản kiểu Newtype. |
| **E0502** | ``cannot borrow `self.blocks` as mutable because it is also borrowed as immutable`` | Giữ tham chiếu `prev_block = self.blocks.get(&prev)` xuyên qua dòng gọi `self.blocks.insert(id, block)` trong `Chain::add_block`. | Đọc xong trường cần thiết (`let prev_ts = prev_block.header.timestamp;`) trước khi gọi `self.blocks.insert(...)` để NLL giải phóng lượt mượn bất biến sớm. |
| **E0382** | `use of moved value: txid` | Quên dẫn xuất `Copy` cho kiểu định danh băm nhỏ (`Hash256`), khiến việc tái sử dụng `txid` ở hai `OutPoint` hoặc trong vòng lặp Merkle bị di chuyển mất quyền sở hữu. | Thêm `#[derive(Clone, Copy)]` cho `Hash256` và `OutPoint` vì chúng chỉ là giá trị sao chép rẻ `32–36` byte trên Stack. |
| **E0596** | ``cannot borrow `blk` as mutable, as it is not declared as mutable`` | Gọi `blk.mine(...)`, `utxo.apply(...)` hoặc `chain.add_block(...)` lên biến khai báo bất biến không có `mut`. | Khai báo `let mut blk = ...` tại nơi khởi tạo khi khối còn phải thay đổi `merkle_root` hoặc `nonce` trong quá trình đào. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa lỗi dưới đây tái hiện đồng thời ba lỗi tầng kiểu và mượn tham chiếu thường gặp khi viết `BlockError`, `Hash256` và `Chain::append_block`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Hash256([u8; 32]);

#[derive(Debug)]
enum TxError {
    DoubleSpend,
}

#[derive(Debug, PartialEq)]
enum BlockError {
    Tx(TxError),
}

struct BlockHeader {
    prev_hash: Hash256,
    timestamp: u64,
}

struct Chain {
    blocks: HashMap<Hash256, BlockHeader>,
}

impl Chain {
    fn append_block(&mut self, id: Hash256, hdr: BlockHeader) -> Result<(), BlockError> {
        let prev = self.blocks.get(&hdr.prev_hash).unwrap();
        self.blocks.insert(id, hdr);
        let _ts = prev.timestamp;
        Ok(())
    }
}

fn check_merkle_root(expected: Hash256) -> bool {
    let raw: [u8; 32] = [0u8; 32];
    expected == raw
}

fn main() {
    let e1 = BlockError::Tx(TxError::DoubleSpend);
    let e2 = BlockError::Tx(TxError::DoubleSpend);
    let _ = e1 == e2;
    let _ = check_merkle_root(Hash256([0u8; 32]));
    let mut c = Chain { blocks: HashMap::new() };
    let _ = c.append_block(Hash256([1u8; 32]), BlockHeader { prev_hash: Hash256([0u8; 32]), timestamp: 1 });
}
```

Đầu ra chẩn đoán thu được trực tiếp từ trình biên dịch `rustc --edition 2024`:

```text
error[E0369]: binary operation `==` cannot be applied to type `&TxError`
  --> /tmp/diag_ch70_a.rs:13:8
   |
11 | #[derive(Debug, PartialEq)]
   |                 --------- in this derive macro expansion
12 | enum BlockError {
13 |     Tx(TxError),
   |        ^^^^^^^
   |
note: an implementation of `PartialEq` might be missing for `TxError`
  --> /tmp/diag_ch70_a.rs:7:1
   |
 7 | enum TxError {
   | ^^^^^^^^^^^^ must implement `PartialEq`
help: consider annotating `TxError` with `#[derive(PartialEq)]`
   |
 7 + #[derive(PartialEq)]
 8 | enum TxError {
   |

error[E0308]: mismatched types
  --> /tmp/diag_ch70_a.rs:36:17
   |
36 |     expected == raw
   |     --------    ^^^ expected `Hash256`, found `[u8; 32]`
   |     |
   |     expected because this is `Hash256`
   |
help: try wrapping the expression in `Hash256`
   |
36 |     expected == Hash256(raw)
   |                 ++++++++   +

error[E0502]: cannot borrow `self.blocks` as mutable because it is also borrowed as immutable
  --> /tmp/diag_ch70_a.rs:28:9
   |
27 |         let prev = self.blocks.get(&hdr.prev_hash).unwrap();
   |                    ----------- immutable borrow occurs here
28 |         self.blocks.insert(id, hdr);
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
29 |         let _ts = prev.timestamp;
   |                   -------------- immutable borrow later used here
```

Tương tự, với nhóm lỗi quên `Copy` trên kiểu băm `txid` dùng chung cho nhiều `OutPoint` (`E0382`) và quên `mut` khi đào khối (`E0596`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (nhóm lỗi Move & Mutability):
#[derive(Clone)]
struct NonCopyHash([u8; 32]);

struct OutPoint {
    txid: NonCopyHash,
    index: u32,
}

struct MinerBlock {
    nonce: u64,
}

impl MinerBlock {
    fn mine(&mut self, max_tries: u64) {
        self.nonce = max_tries;
    }
}

fn main() {
    let txid = NonCopyHash([7u8; 32]);
    let _a = OutPoint { txid, index: 0 };
    let _b = OutPoint { txid, index: 1 };

    let blk = MinerBlock { nonce: 0 };
    blk.mine(100);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0382]: use of moved value: `txid`
  --> /tmp/diag_ch70_b.rs:22:25
   |
20 |     let txid = NonCopyHash([7u8; 32]);
   |         ---- move occurs because `txid` has type `NonCopyHash`, which does not implement the `Copy` trait
21 |     let _a = OutPoint { txid, index: 0 };
   |                         ---- value moved here
22 |     let _b = OutPoint { txid, index: 1 };
   |                         ^^^^ value used here after move
   |
help: consider cloning the value if the performance cost is acceptable
   |
21 |     let _a = OutPoint { txid: txid.clone(), index: 0 };
   |                             ++++++++++++++

error[E0596]: cannot borrow `blk` as mutable, as it is not declared as mutable
  --> /tmp/diag_ch70_b.rs:25:5
   |
25 |     blk.mine(100);
   |     ^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
24 |     let mut blk = MinerBlock { nonce: 0 };
   |         +++
```

Lưu ý lỗi `E0502` trong `Chain::add_block` của `code/ch70/src/main.rs`: nếu bạn nhìn vào dòng 501–557 trong crate, `prev_block` được dùng lần cuối ở dòng `517` (`prev_block.header.timestamp`), còn lệnh `self.blocks.insert(id, block)` nằm ở dòng `557`. Nhờ cơ chế **Non-Lexical Lifetimes (`NLL`)** của Rust ([Chương 08](./chuong_08.md)), thời gian sống của lượt mượn bất biến `prev_block` tự động kết thúc ngay sau lần sử dụng cuối cùng tại dòng `517`, cho phép `self.blocks.insert` ở dòng `557` mượn `&mut self.blocks` hợp lệ mà không cần một khối ngoặc nhọn dư thừa nào!

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Blockchain ghép bốn ý tưởng cổ điển cùng động cơ khuyến khích**: Hàm băm mật mã (`SHA-256`), cây Merkle, chuỗi băm bất biến và bằng chứng công việc (`PoW`) tồn tại từ thập niên 1970–1990; đóng góp cốt lõi của Bitcoin là gắn phần thưởng và phí giao dịch vào nhánh tích lũy nhiều công việc nhất.
2. **Chi tiết cấp bit và tuần tự hóa quyết định an toàn đồng thuận**: Lệch biên đệm `55/56` byte, dùng `+` thay cho `.wrapping_add`, thiếu `sha256d` trước tấn công mở rộng độ dài, nhân đôi nút lẻ Merkle (`CVE-2012-2459`), hoặc thiếu tiền tố độ dài `owner` và `coinbase_height` (`BIP34`) đều trực tiếp phá vỡ đồng thuận.
3. **Bằng chứng Merkle rút gọn xác thực thành viên từ $O(n)$ xuống $O(\log_2 n)$**: Chỉ cần `ProofStep` dọc đường đi từ lá lên gốc là ví nhẹ SPV xác minh được giao dịch nằm trong khối mà không cần tải toàn bộ thân khối.
4. **UTXO tách biệt đọc-kiểm-tra với ghi-trạng-thái và triệt tiêu tiêu hai lần**: Tiền không phải một con số dư nằm yên mà là tập các `OutPoint` chưa tiêu; việc dùng `UtxoSet::check(&self, tx, &spent)` kết hợp `seen_in_tx` và `spent_in_block` chặn đứng tiêu hai lần cả trong nội bộ một giao dịch lẫn giữa các giao dịch trong cùng khối.
5. **Nhánh thắng được quyết định bởi tổng công việc lớn hơn nghiêm ngặt, không phải chiều cao**: Khi một nhánh rẽ vượt lên về tổng công việc tích lũy (`w > work[tip]`), chuỗi tự động tái tổ chức và các giao dịch ở nhánh thua bị gỡ khỏi lịch sử chính thống — đó là lý do thực tiễn phải chờ đủ số khối xác nhận.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Điều chỉnh độ khó thích ứng kèm giới hạn chống gian lận thời gian)**:
   Mở rộng kiểu `Chain` trong crate `ch70` với phương thức `pub fn next_difficulty(&self, period: u64, target_secs_per_block: u64) -> u32`:
   - Chỉ điều chỉnh khi chuỗi vừa hoàn thành một chu kỳ `period` khối (`h > 0 && (h + 1) % period == 0`); nếu chưa tới mốc, giữ nguyên `tip.header.difficulty`.
   - Lần ngược đúng `period - 1` bước từ `self.tip` về khối đầu cửa sổ để tính thời gian thực tế `actual` (tối thiểu `1` giây) so với `expected = (period - 1) * target_secs_per_block`.
   - Giới hạn tỷ lệ `actual / expected` trong đoạn `[0.25, 4.0]` (chặn kẻ tấn công khai gian dấu thời gian kéo độ khó về đáy chỉ trong một chu kỳ), tính `adjustment = -(ratio.log2()).round() as i64`, rồi kẹp kết quả cuối cùng trong dải `1..=240`.
   - Viết `#[test]` và `fn main()` chứng minh: `3` khối đào mất `3` giây thay vì mục tiêu `12` giây (nhanh gấp `4×`) tăng độ khó từ `8` lên `10` bit tại `period = 4`, và giữ nguyên `8` bit khi `period = 5`.

2. **Bài tập 2 (Trung bình — Ví nhẹ SPV `LightClient` xác minh giao dịch không cần thân khối)**:
   Xây dựng hai kiểu mới trên nền `BlockHeader`, `Hash256`, `MerkleTree`, `ProofStep` của crate `ch70`:
   - `pub struct LightClient { pub headers: Vec<BlockHeader> }` chỉ lưu tiêu đề khối (`84` byte tuần tự hóa trong `ch70`, `80` byte theo chuẩn Bitcoin) mà không giữ thân khối hay `UtxoSet`.
   - `pub enum VerifyOutcome { Confirmed { depth: usize }, BlockNotFound, BadProof, HeaderBelowDifficulty }`.
   - Cài đặt `pub fn verify(&self, tx_id: Hash256, proof: &[ProofStep], block_id: Hash256) -> VerifyOutcome` kiểm tra tuần tự: tìm tiêu đề khớp `block_id`, kiểm tra `header.meets_difficulty()`, kiểm tra `MerkleTree::verify(tx_id, proof, header.merkle_root)`, và trả về độ sâu xác nhận `self.headers.len() - pos`.
   - Viết `#[test]` và `fn main()` kiểm chứng giao dịch hợp lệ trả về `Confirmed { depth: 1 }`, giao dịch giả mạo trả về `BadProof`, và tiêu đề chưa đủ PoW trả về `HeaderBelowDifficulty`.

3. **Bài tập 3 (Nâng cao — Tìm Tổ tiên Chung Gần nhất (LCA) & Kế hoạch Tái tổ chức Chuỗi Nguyên tử)**:
   Xây dựng công cụ phân tích nhánh rẽ trên `Chain` của crate `ch70`:
   - Định nghĩa `pub struct ReorgPlan { pub lca: Hash256, pub disconnect: Vec<Hash256>, pub connect: Vec<Hash256> }`.
   - Viết `pub fn plan_reorg(chain: &Chain, old_tip: Hash256, new_tip: Hash256) -> Option<ReorgPlan>`: thu thập toàn bộ tổ tiên của `old_tip`, lần ngược từ `new_tip` để tìm tổ tiên chung gần nhất (`lca`), lập danh sách `connect` theo thứ tự xuôi từ con trực tiếp của `lca` tới `new_tip`, và danh sách `disconnect` theo thứ tự ngược từ `old_tip` về con trực tiếp của `lca`.
   - Viết thêm `pub fn replay_after_reorg(chain: &Chain, plan: &ReorgPlan) -> UtxoSet` lấy `chain.utxo_at(plan.lca)` làm điểm xuất phát và áp dụng lần lượt các khối trong `plan.connect`.
   - Viết `#[test]` và `fn main()` kiểm chứng trên một cú rẽ nhánh từ khối chung `a1` (`genesis -> a1 -> a2` bị nhánh `genesis -> a1 -> r2 -> r3` vượt mặt): chứng minh `plan.lca == a1_id` (chứ không về tận `genesis`!), `plan.disconnect == vec![a2_id]`, `plan.connect == vec![r2_id, r3_id]`, và `replay_after_reorg(&c, &plan) == c.utxo_at(c.tip)`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Để đo một cửa sổ `period` khối liên tiếp, lưu ý rằng `period` khối tạo thành đúng `period - 1` khoảng thời gian giữa khối đầu và khối cuối cửa sổ. Vì vậy bạn cần lặp `for _ in 0..period - 1` theo `prev_block_hash`, tránh lặp `period` lần (sẽ bị lệch 1 khối sang cửa sổ trước đó!). Sau khi lấy `ratio = (actual as f64 / expected as f64).clamp(0.25, 4.0)`, dùng `-(ratio.log2()).round() as i64` vì nếu `actual = 0.25 * expected` (nhanh gấp 4 lần) thì `log2(0.25) = -2`, đổi dấu thành `+2` bit độ khó!
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
impl Chain {
    /// Điều chỉnh độ khó mỗi `period` khối để bám sát `target_secs_per_block`.
    pub fn next_difficulty(&self, period: u64, target_secs_per_block: u64) -> u32 {
        let h = self.tip_height();
        let tip = &self.blocks[&self.tip];
        if period <= 1 || h == 0 || (h + 1) % period != 0 {
            return tip.header.difficulty;
        }

        // Cửa sổ gồm `period` khối tương ứng với `period - 1` khoảng thời gian.
        let mut id = self.tip;
        for _ in 0..period - 1 {
            match self.blocks.get(&id) {
                Some(b) if b.header.prev_block_hash != Hash256::ZERO => {
                    id = b.header.prev_block_hash;
                }
                _ => return tip.header.difficulty,
            }
        }
        let start = self.blocks[&id].header.timestamp;
        let actual = tip.header.timestamp.saturating_sub(start).max(1);
        let expected = (period - 1) * target_secs_per_block.max(1);

        // Chặn trong dải [0.25, 4.0] để chống thao túng dấu thời gian kéo độ khó xuống đáy.
        let ratio = (actual as f64 / expected as f64).clamp(0.25, 4.0);
        let adjustment = -(ratio.log2()).round() as i64;
        (tip.header.difficulty as i64 + adjustment).clamp(1, 240) as u32
    }
}

#[test]
fn exercise_1_fast_blocks_raise_difficulty() {
    let mut c = Chain::new(8, 50);
    // Khối thủy tổ (t=0) + 3 khối cách nhau 1 giây; mục tiêu 4 giây/khối:
    // 3 khoảng mất 3 giây thay vì 12 giây → nhanh gấp 4× → +2 bit độ khó
    for t in 1..=3u64 {
        let b = c.mine_new_block("An", vec![], t).unwrap();
        c.add_block(b).unwrap();
    }
    assert_eq!(c.next_difficulty(4, 4), 10);
    assert_eq!(
        c.next_difficulty(5, 4),
        8,
        "chưa tới mốc chu kỳ điều chỉnh thì phải giữ nguyên"
    );
}

fn main() {
    let mut c = Chain::new(8, 50);
    for t in 1..=3u64 {
        let b = c.mine_new_block("An", vec![], t).unwrap();
        c.add_block(b).unwrap();
    }
    let next = c.next_difficulty(4, 4);
    assert_eq!(next, 10);
    println!("Bài tập 1 hoàn tất: độ khó mới = {next} bit (tăng +2 bit vì đào nhanh gấp 4×)");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Ví nhẹ SPV chỉ cần lưu `Vec<BlockHeader>`. Bên trong `verify`, hãy tìm chỉ số `pos` của tiêu đề khớp `block_id`, kiểm tra `!header.meets_difficulty()` trước (từ chối ngay nếu kẻ gửi chưa bỏ công sức đào hợp lệ), sau đó gọi `MerkleTree::verify(tx_id, proof, header.merkle_root)`. Điểm giới hạn quan trọng của SPV: vì không lưu `UtxoSet`, ví nhẹ **tin tưởng** rằng nhánh có tổng công việc cao nhất chỉ chứa các giao dịch hợp lệ về luật tiền tệ.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct LightClient {
    /// Chỉ giữ phần đầu khối, không tải thân khối hay UTXO (Bitcoin: 80 byte/header).
    pub headers: Vec<BlockHeader>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum VerifyOutcome {
    Confirmed { depth: usize },
    BlockNotFound,
    BadProof,
    HeaderBelowDifficulty,
}

impl LightClient {
    pub fn verify(
        &self,
        tx_id: Hash256,
        proof: &[ProofStep],
        block_id: Hash256,
    ) -> VerifyOutcome {
        let Some(pos) = self.headers.iter().position(|h| h.id() == block_id) else {
            return VerifyOutcome::BlockNotFound;
        };
        let header = &self.headers[pos];
        if !header.meets_difficulty() {
            return VerifyOutcome::HeaderBelowDifficulty;
        }
        if !MerkleTree::verify(tx_id, proof, header.merkle_root) {
            return VerifyOutcome::BadProof;
        }
        VerifyOutcome::Confirmed {
            depth: self.headers.len() - pos,
        }
    }
}

#[test]
fn exercise_2_light_client_confirms_tx_without_block_body() {
    let mut c = Chain::new(8, 50);
    let b = c.mine_new_block("An", vec![], 1).unwrap();
    let (block_id, tx_id) = (b.id(), b.transactions[0].id());
    let leaves: Vec<Hash256> = b.transactions.iter().map(|t| t.id()).collect();
    let proof = MerkleTree::build(&leaves).prove(0).unwrap();
    let mut bad_header = b.header.clone();
    bad_header.difficulty = 200; // Cố tình đòi độ khó cao bất khả thi để test từ chối PoW
    let bad_id = bad_header.id();

    let headers = vec![b.header.clone(), bad_header];
    c.add_block(b).unwrap();
    let client = LightClient { headers };

    assert_eq!(
        client.verify(tx_id, &proof, block_id),
        VerifyOutcome::Confirmed { depth: 2 }
    );
    assert_eq!(
        client.verify(sha256(b"forged"), &proof, block_id),
        VerifyOutcome::BadProof
    );
    assert_eq!(
        client.verify(tx_id, &proof, bad_id),
        VerifyOutcome::HeaderBelowDifficulty
    );
    assert_eq!(
        client.verify(tx_id, &proof, sha256(b"missing")),
        VerifyOutcome::BlockNotFound
    );
}

fn main() {
    let mut c = Chain::new(8, 50);
    let b = c.mine_new_block("An", vec![], 1).unwrap();
    let (block_id, tx_id) = (b.id(), b.transactions[0].id());
    let leaves: Vec<Hash256> = b.transactions.iter().map(|t| t.id()).collect();
    let proof = MerkleTree::build(&leaves).prove(0).unwrap();
    let client = LightClient {
        headers: vec![b.header.clone()],
    };
    c.add_block(b).unwrap();
    let res = client.verify(tx_id, &proof, block_id);
    assert_eq!(res, VerifyOutcome::Confirmed { depth: 1 });
    println!("Bài tập 2 hoàn tất: ví nhẹ SPV xác minh giao dịch → {res:?}");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Để tìm Tổ tiên Chung Gần nhất (`lca`) giữa `old_tip` và `new_tip` trong `Chain::blocks`: bước 1 lần ngược từ `old_tip` về `Hash256::ZERO` và lưu tất cả `Hash256` đã đi qua vào `old_ancestors: HashSet<Hash256>`. Bước 2 lần ngược từ `new_tip`: nếu khối hiện tại chưa nằm trong `old_ancestors`, đẩy vào `connect` rồi lùi về `prev_block_hash`; ngay khi chạm phần tử đầu tiên nằm trong `old_ancestors`, đó chính là `lca`! Đừng quên gọi `connect.reverse()` để sắp từ khối cũ nhất tới `new_tip`. Bước 3 lần ngược từ `old_tip` tới khi chạm `lca` (không thêm `lca`) để thu được `disconnect`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, PartialEq, Eq)]
pub struct ReorgPlan {
    pub lca: Hash256,
    pub disconnect: Vec<Hash256>,
    pub connect: Vec<Hash256>,
}

pub fn plan_reorg(chain: &Chain, old_tip: Hash256, new_tip: Hash256) -> Option<ReorgPlan> {
    let mut old_ancestors = HashSet::new();
    let mut cur = old_tip;
    while cur != Hash256::ZERO {
        let blk = chain.blocks.get(&cur)?;
        old_ancestors.insert(cur);
        cur = blk.header.prev_block_hash;
    }

    let mut connect = Vec::new();
    let mut cur_new = new_tip;
    let lca = loop {
        if old_ancestors.contains(&cur_new) {
            break cur_new;
        }
        let blk = chain.blocks.get(&cur_new)?;
        connect.push(cur_new);
        cur_new = blk.header.prev_block_hash;
        if cur_new == Hash256::ZERO && !old_ancestors.contains(&Hash256::ZERO) {
            return None;
        }
    };
    connect.reverse();

    let mut disconnect = Vec::new();
    let mut cur_old = old_tip;
    while cur_old != lca {
        let blk = chain.blocks.get(&cur_old)?;
        disconnect.push(cur_old);
        cur_old = blk.header.prev_block_hash;
    }

    Some(ReorgPlan {
        lca,
        disconnect,
        connect,
    })
}

pub fn replay_after_reorg(chain: &Chain, plan: &ReorgPlan) -> UtxoSet {
    let mut utxo = chain.utxo_at(plan.lca);
    for id in &plan.connect {
        for tx in &chain.blocks[id].transactions {
            utxo.apply(tx);
        }
    }
    utxo
}

#[test]
fn exercise_3_plan_reorg_finds_lca_and_matches_utxo() {
    let mut c = Chain::new(8, 50);
    // Nhánh chung qua khối a1: genesis -> a1
    let a1 = c.mine_new_block("Shared", vec![], 1).unwrap();
    let a1_id = a1.id();
    assert_eq!(c.add_block(a1), Ok(true));

    // Nhánh An đi tiếp a2: genesis -> a1 -> a2
    let a2 = c.mine_new_block("An", vec![], 2).unwrap();
    let a2_id = a2.id();
    assert_eq!(c.add_block(a2), Ok(true));
    let old_tip = c.tip;

    // Nhánh Rival rẽ tại chính a1 với r2, r3 để tái tổ chức
    let r2 = c.mine_on(a1_id, "Rival", vec![], 10).unwrap();
    let r2_id = r2.id();
    assert_eq!(c.add_block(r2), Ok(false));

    let r3 = c.mine_on(r2_id, "Rival", vec![], 11).unwrap();
    let r3_id = r3.id();
    assert_eq!(c.add_block(r3), Ok(true));

    let plan = plan_reorg(&c, old_tip, c.tip).expect("phải tìm thấy LCA");
    assert_eq!(plan.lca, a1_id, "LCA phải dừng ở khối chung a1 chứ không lùi về genesis");
    assert_eq!(plan.disconnect, vec![a2_id]);
    assert_eq!(plan.connect, vec![r2_id, r3_id]);

    let replayed = replay_after_reorg(&c, &plan);
    assert_eq!(replayed, c.utxo_at(c.tip));
    assert_eq!(replayed.balance("Shared"), 50);
    assert_eq!(replayed.balance("An"), 0);
    assert_eq!(replayed.balance("Rival"), 100);
}

fn main() {
    let mut c = Chain::new(8, 50);
    let a1 = c.mine_new_block("Shared", vec![], 1).unwrap();
    let a1_id = a1.id();
    c.add_block(a1).unwrap();
    let a2 = c.mine_new_block("An", vec![], 2).unwrap();
    c.add_block(a2).unwrap();
    let old_tip = c.tip;

    let r2 = c.mine_on(a1_id, "Rival", vec![], 10).unwrap();
    let r2_id = r2.id();
    c.add_block(r2).unwrap();
    let r3 = c.mine_on(r2_id, "Rival", vec![], 11).unwrap();
    c.add_block(r3).unwrap();

    let plan = plan_reorg(&c, old_tip, c.tip).unwrap();
    let utxo = replay_after_reorg(&c, &plan);
    assert_eq!(utxo, c.utxo_at(c.tip));
    println!(
        "Bài tập 3 hoàn tất: LCA={}, gỡ {} khối, nối {} khối, số dư Rival={}",
        plan.lca.short(),
        plan.disconnect.len(),
        plan.connect.len(),
        utxo.balance("Rival")
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Satoshi Nakamoto — *Bitcoin: A Peer-to-Peer Electronic Cash System* (2008) & NIST *FIPS 180-4: Secure Hash Standard (SHA-256)*.
2. Petar Maymounkov & David Mazières — *Kademlia: A Peer-to-Peer Information System Based on the XOR Metric* (IPTPS, 2002) & Miguel Castro, Barbara Liskov — *Practical Byzantine Fault Tolerance* (OSDI, 1999).
3. Gavin Wood — *Ethereum Yellow Paper* (Keccak-256, RLP, EIP-1559), *Ethereum Contract ABI Specification*, & *CosmWasm / Solana Runtime Architecture*.
