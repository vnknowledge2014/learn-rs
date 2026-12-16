# Chương 73: Ethereum với Rust — Keccak-256, ABI, RLP & Alloy (Ethereum Tooling in Rust)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate `code/ch73` tự triển khai Keccak-256, mã hóa ABI, RLP và cấu trúc EIP-1559 **100% thuần `std`** kiểm chứng từng byte với chữ ký ERC-20 chuẩn; kết nối RPC mạng Ethereum thật sử dụng crate `alloy` hoặc `ethers-rs`.

## Giới thiệu & Mục tiêu học tập

Ở [Chương 70](./chuong_70.md) và [Chương 71](./chuong_71.md), chúng ta đã dựng lõi blockchain theo mô hình UTXO dùng hàm băm SHA-256 cùng mạng ngang hàng P2P, rồi bước sang [Chương 72](./chuong_72.md) để đối chiếu hai mô hình hợp đồng thông minh viết bằng Rust là CosmWasm và Solana. Bước sang **Ethereum (EVM)**, toàn bộ ngăn xếp mật mã và tuần tự hóa lại vận hành theo một ngôn ngữ hoàn toàn khác: Ethereum không dùng SHA-256 như Bitcoin, cũng không dùng tài khoản tách rời gắn chữ ký Ed25519 như Solana, mà đứng trên một nền móng gồm **Keccak-256**, **chữ ký hàm 4-byte**, **mã hóa ABI 32-byte theo cấu trúc đầu–đuôi**, **tuần tự hóa RLP song ánh**, và **phong bì giao dịch EIP-1559**. Mọi công cụ sản xuất lớn của hệ sinh thái Ethereum bằng Rust hiện nay — từ thư viện `alloy-rs`, bộ thực thi `revm` cho đến nút đồng thuận `reth` — thực chất đều là những lớp trừu tượng hiệu năng cao bọc quanh năm cơ chế lõi này.

Trong lập trình hệ thống Web3, các hàm tuần tự hóa và băm không cho phép sai số xấp xỉ: một sai lệch dù chỉ bằng **một bit trong một byte đệm**, một dấu cách thừa trong chuỗi chữ ký hàm, hay một byte `0x00` đặt nhầm trong số nguyên RLP đều không tạo ra lỗi biên dịch hay ngoại lệ rõ ràng, mà lặng lẽ sinh ra **một giá trị băm khác hoàn toàn**, đẩy tài sản vào hố đen vĩnh viễn hoặc bị toàn mạng lưới từ chối không thương tiếc. Lịch sử phát triển Ethereum đã ghi nhận bốn lớp sự cố thực tế gắn trực tiếp với các cơ chế của chương này:

1. **Thảm họa một byte `0x01` so với `0x06` (Keccak-256 gốc vs chuẩn NIST FIPS 202 SHA3-256)**: Khi mạng Ethereum Frontier ra mắt tháng 7/2015, giao thức đã đóng đinh vào bản đệ trình **Keccak-256** gốc dùng byte tách miền đệm `0x01`. Chỉ vài tuần sau (tháng 8/2015), Viện Tiêu chuẩn NIST chính thức ban hành chuẩn **FIPS 202 SHA3-256** và đổi byte tách miền đó thành `0x06`! Thuật toán hoán vị lõi `Keccak-f[1600]` giống hệt nhau, tốc độ giống nhau, nhưng mọi chuỗi băm đầu ra hoàn toàn khác nhau. Nhiều kỹ sư thời kỳ đầu cài đặt thư viện `sha3` tiêu chuẩn của ngôn ngữ lập trình để suy ra địa chỉ ví Ethereum hoặc xác minh chữ ký `ecrecover`, dẫn đến tạo ra các địa chỉ ma không khớp khóa riêng thực tế và gây thất thoát tiền không thể khôi phục khi gửi tài sản vào địa chỉ sai.
2. **Tấn công Va chạm Chữ ký Hàm 4-Byte (*Selector Collision* & *Transparent Proxy Clash*)**: Để tiết kiệm không gian trên chuỗi, EVM chỉ lấy đúng **4 byte đầu tiên** của mã băm `keccak256` chữ ký hàm làm bộ chọn (*function selector*), giới hạn không gian định danh ở mức $2^{32} \approx 4{,}29 \times 10^9$ giá trị. Theo nghịch lý ngày sinh (*Birthday Paradox*), chỉ cần tính khoảng $2^{16} = 65\,536$ hàm băm là đã có xác suất cao tìm thấy hai hàm khác hẳn nhau nhưng trùng chữ ký 4-byte, và việc vét cạn để khớp một chữ ký mục tiêu trên GPU chỉ mất vài giây! Lỗ hổng nổi tiếng **Proxy Selector Clashing** xảy ra khi một hàm quản trị trên hợp đồng Proxy (chẳng hạn `upgradeTo(...)`) tình cờ hoặc cố ý chia sẻ cùng 4 byte selector với một hàm công khai trong hợp đồng triển khai phía sau (ví dụ hàm `clash550254402()`), buộc chuẩn **Transparent Upgradeable Proxy** phải tách cứng quyền gọi theo `msg.sender == admin`. Tương tự, các kẻ lừa đảo từng tạo hàm độc hại trùng 4-byte selector với các hàm phổ biến để đánh lừa ví hiển thị sai tên hành động khi người dùng ký mù (*blind signing*).
3. **Lỗi "Dirty High Bits" trong Giải mã ABI & Giao dịch Khả biến (*Malleability*) do RLP Phi chuẩn**: Đặc tả Solidity ABI nhồi `address` (`20` byte) và `bool` (`1` byte) vào các ô `32` byte căn phải bằng cách đệm byte `0x00` ở đầu. Nếu bộ giải mã (cả trên chuỗi lẫn bộ lập chỉ mục viết bằng Rust/Go) bỏ qua bước kiểm tra các byte đệm cao (`d[..12]` của `address` hay `d[..16]` của `u128`), kẻ tấn công có thể nhồi rác vào vùng đệm cao để lừa tầng ứng dụng ghi nhận hai địa chỉ khác nhau cho cùng một thực thể, hoặc làm cắt cụt âm thầm các số `uint256` vượt quá `u128::MAX`. Tương tự, trong **RLP**, nếu không ép quy tắc mã hóa tối giản (*canonical encoding*) — ví dụ cho phép viết số `0` thành `[0x00]` thay vì chuỗi rỗng `0x80`, hay viết `0x0f` thành `[0x81, 0x0f]` — thì hai dãy byte khác nhau sẽ giải mã ra cùng một giao dịch nhưng mang **hai mã băm giao dịch (`tx_hash`) khác nhau**, phá vỡ tính duy nhất của bộ nhớ đệm mempool và gốc cây trạng thái *Merkle Patricia Trie*.
4. **Cú sốc Biến động Phí EIP-1559 (London Upgrade 08/2021) & Tắc nghẽn Mempool do Lỗi Thay thế Nonce**: Trước EIP-1559, cơ chế đấu giá kín giá đầu (*first-price auction*) khiến người dùng và bot giao dịch thường xuyên trả hớ gấp nhiều lần phí thực tế trong các đợt mở bán NFT hoặc thanh lý DeFi biến động mạnh. Sau nâng cấp London, `base_fee` tự động co giãn tối đa $\pm 12{,}5\%$ mỗi khối theo mức độ đầy: chỉ sau `8` khối đầy liên tiếp, `base_fee` nhảy vọt $(1{,}125)^8 \approx 2{,}566\times$ (và sau `20` khối tăng hơn `10,5×`), khiến các giao dịch đặt trần `max_fee` quá sát lập tức trở nên vô hiệu. Đồng thời, nhiều bot chênh lệch giá khi thấy giao dịch bị kẹt ở `nonce` hiện tại đã cố gửi giao dịch thay thế chỉ tăng `max_fee` mà quên tăng `max_priority_fee` thêm tối thiểu `10%` — kết quả bị nút Geth/Reth từ chối im lặng (`replacement transaction underpriced`) và làm đóng băng toàn bộ hàng đợi giao dịch phía sau.

Chương này tháo rời và tự tay xây dựng lại toàn bộ ngăn xếp Ethereum lõi bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài, chạy tất định ngoại tuyến) trong crate [code/ch73/src/main.rs](./code/ch73/src/main.rs), đồng thời đối chiếu trực tiếp với thiết kế của hệ sinh thái **`alloy-rs`** ngoài thực tế:

| Thành phần cốt lõi | Nhiệm vụ trong giao thức Ethereum | Ánh xạ trong `code/ch73/src/main.rs` |
|---|---|---|
| **Keccak-256 (`0x01`)** | Hàm băm bọt biển cho địa chỉ EOA/`CREATE`/`CREATE2`, selector, `topic0` và chữ ký giao dịch | `RC`, `ROTC`, `PIL`, `keccak_f`, `keccak256`, `hex` |
| **Chữ ký Hàm & Sự kiện** | Rút `4` byte định tuyến hàm EVM và `32` byte chủ đề lọc nhật ký sự kiện `eth_getLogs` | `selector`, `event_topic` |
| **Mã hóa & Giải mã ABI** | Đóng gói tham số tĩnh/động vào các ô `32` byte và giải mã an toàn chống tràn/đệm bẩn | `AbiValue`, `abi_encode`, `build_calldata`, `read_uint`, `read_address` |
| **Tuần tự hóa RLP** | Đóng gói song ánh chuỗi byte, số nguyên không 0 đầu và danh sách lồng nhau | `Rlp`, `Rlp::encode`, `Rlp::uint` |
| **Giao dịch EIP-1559** | Phong bì `0x02`, tính tải trọng ký, chi phí khóa tối đa và giá gas thực trả theo `base_fee` | `Tx1559`, `signing_payload`, `signing_hash`, `max_cost`, `effective_gas_price` |
| **Ràng buộc Kiểu (`sol!`)** | Biến giao diện ABI thô thành phương thức Rust kiểm kiểu tĩnh lúc biên dịch | `struct Erc20`, `address_from_hex` |

Kiến thức trong chương kế thừa trực tiếp biểu diễn bit, thứ tự byte big/little-endian và số học bù hai ở [Chương 01](./chuong_01.md) và [Chương 03](./chuong_03.md), sở hữu và vay mượn lát cắt ở [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md), kiểu `enum` và xử lý lỗi không mất dữ liệu bằng `Option`/`Result` ở [Chương 10](./chuong_10.md)–[Chương 11](./chuong_11.md), kiểu bọc Newtype và rào cản kiểu ở [Chương 20](./chuong_20.md), macro thủ tục sinh mã nguồn ở [Chương 23](./chuong_23.md)–[Chương 24](./chuong_24.md), đối chiếu trực tiếp với hàm băm SHA-256 của Bitcoin ở [Chương 70](./chuong_70.md) và mô hình hợp đồng Rust ở [Chương 72](./chuong_72.md), trước khi trở thành công cụ gửi lệnh trực tiếp cho bot kinh doanh chênh lệch giá CEX–DEX và MEV ở [Chương 78](./chuong_78.md). Các thuật ngữ chuyên ngành song ngữ được thống nhất tại [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập:
- Phân biệt chuẩn Keccak-256 của Ethereum với NIST SHA3-256 và cài đặt hoán vị Keccak-f[1600] thuần Rust.
- Tính chữ ký hàm bốn byte, chủ đề sự kiện ba mươi hai byte và phân tích rủi ro va chạm.
- Mã hóa và giải mã Solidity ABI theo bố cục đầu đuôi ba mươi hai byte kèm kiểm tra đệm.
- Thiết lập mã hóa RLP song ánh tối giản cho chuỗi byte, số nguyên và danh sách lồng nhau.
- Mô hình hóa giao dịch EIP-1559, giá gas hiệu dụng và ràng buộc kiểu hợp đồng giống Alloy.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy tưởng tượng bạn cần gửi một hợp đồng chuyển tiền quốc tế tới một **ngân hàng tự động không có nhân viên người thật (EVM)** — một cỗ máy cơ khí lạnh lùng chỉ hiểu duy nhất các dòng mã nhị phân sắp xếp đúng vị trí từng milimet. Để giao dịch của bạn đi qua cổng máy, bức thư phải được chuẩn hóa qua năm quy trình nghiêm ngặt sau:

```text
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│   HÌNH TƯỢNG: BƯU KIỆN ETHEREUM — TỪ CON DẤU KECCAK ĐẾN PHONG BÌ PHÍ EIP-1559                  │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                │
│  [1] KECCAK-256 vs SHA-3 = CÙNG KHUÔN ÉP SÁP, KHÁC ĐÚNG MỘT DẤU CHẤM ĐUÔI                      │
│      • Thợ đóng dấu Ethereum nhỏ 1 giọt mực mã `0x01` rồi ép bọt biển 1600 bit 24 vòng.        │
│      • Thợ tiêu chuẩn NIST lại nhỏ giọt mực mã `0x06`.                                         │
│      • Khuôn giống hệt nhau nhưng 1 giọt mực khác khiến dấu vân tay đảo ~50% số bit!           │
│                                                                                                │
│  [2] FUNCTION SELECTOR (4 BYTE) = MÃ BƯU ĐIỆN RÚT GỌN TRÊN GÓC PHONG BÌ                        │
│      • "transfer(address,uint256)" ──Keccak──► `a9059cbb` + 28 byte sau bị cắt bỏ.             │
│      • Vì chỉ giữ 4 chữ số hex kép (4,29 tỷ mã), hai hàm khác nhau CÓ THỂ trùng mã!            │
│      • Ngược lại, `topic0` của log sự kiện giữ cả 32 byte như số hồ sơ lưu trữ tuyệt đối.      │
│                                                                                                │
│  [3] SOLIDITY ABI = TỦ HỒ SƠ TOÀN NGĂN ĐỒNG NHẤT 32 BYTE                                       │
│      ┌──────────┬────────────────────────────────┬─────────────────────────────────────────┐   │
│      │ a9059cbb │ 000…000 742d…f44e (địa chỉ)    │ 000…000 000f4240 (1.000.000)            │   │
│      └──────────┴────────────────────────────────┴─────────────────────────────────────────┘   │
│        Selector         Ngăn 0 (32 byte)                 Ngăn 1 (32 byte)                      │
│      • Còn dữ liệu dài bất định (`string`, `bytes`, mảng)? Ngăn Đầu (Head) chỉ đặt TẤM THẺ     │
│        GHI SỐ PHÒNG (`offset` tính từ VÁCH NGĂN SAU SELECTOR!), nội dung nằm ở kho Đuôi (Tail) │
│                                                                                                │
│  [4] RLP = THÙNG HÀNG TỐI GIẢN KHÔNG CHO NHÉT GIẤY ĐỘN                                         │
│      • Số 0? KHÔNG ĐƯỢC bọc thành `[0x00]`; phải gửi hộp RỖNG `0x80`!                          │
│      • 1 byte nhỏ < 128 (`0x0f`)? Đi trần thẳng luôn `0x0f`, cấm dán nhãn độ dài `0x81 0x0f`!  │
│      • Ràng buộc tối giản bảo đảm MỘT món hàng chỉ có DUY NHẤT một mã bưu kiện (song ánh).     │
│                                                                                                │
│  [5] EIP-1559 = GIÁ NIÊM YẾT CỐNG HIẾN + TIỀN BO + TRẦN BẢO HIỂM                               │
│      • Tổng giá tối đa trả mỗi gas = `max_fee` (trần không bao giờ bị vượt).                   │
│      • Phí thực trả = `base_fee` (BỊ ĐỐT SẠCH!) + `min(max_priority_fee, max_fee - base_fee)`. │
│      • Nếu `base_fee > max_fee`: thư KHÔNG được nhận lên xe (hàm trả `None`), nằm chờ tiếp!    │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sức mạnh của hình tượng này nằm ở chỗ nó tách bạch rõ hai mục tiêu hoàn toàn khác nhau của tầng dữ liệu Ethereum mà người mới hay đánh đồng làm một:
- **Vì sao Ethereum cần tới *hai* chuẩn mã hóa song song là RLP và ABI?**
  **RLP** sống ở **tầng giao thức đồng thuận (L1 envelope & Merkle Patricia Trie)**: nó cần nhỏ gọn tối đa cho các số nhỏ (`nonce = 15` chỉ tốn `1` byte thay vì `32` byte), không cần biết kiểu dữ liệu ngữ nghĩa (chỉ biết byte và danh sách), nhưng phải tuyệt đối **song ánh** để mọi nút mạng băm ra đúng một mã giao dịch và một gốc trạng thái.
  Ngược lại, **Solidity ABI** sống ở **tầng máy ảo thực thi hợp đồng (EVM calldata & return data)**: EVM đọc bộ nhớ theo từ máy **256-bit (`32` byte)** trên mỗi lệnh `CALLDATALOAD`, nên việc căn chỉnh mọi phần tử theo bội số của `32` byte cho phép hợp đồng nhảy trực tiếp tới tham số thứ `k` trong thời gian hằng số $O(1)$ (`4 + 32 * k`) mà không cần giải mã tuần tự từng độ dài như RLP!

Tuy nhiên, hình tượng cũng có điểm dừng: trong tủ hồ sơ đời thực, nếu bạn ghi sai số phòng lệch `4` centimet thì nhân viên vẫn tự nhìn thấy phòng bên cạnh; còn trên EVM, lệch gốc tọa độ `4` byte vì quên trừ selector sẽ đọc nhầm `4` byte cuối của ngăn này ghép với `28` byte đầu của ngăn kế tiếp, biến số dư thành một con số khổng lồ vô nghĩa! Để không bao giờ mắc những lỗi thầm lặng đó, hãy mổ xẻ từng lớp cơ chế kỹ thuật bên dưới theo đúng mã nguồn [code/ch73/src/main.rs](./code/ch73/src/main.rs).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Keccak-f[1600], Cấu trúc Bọt biển (Sponge) & Ranh giới một byte (`0x01` vs `0x06`)

Ở [Chương 70](./chuong_70.md), hàm băm **SHA-256** hoạt động theo kiến trúc **Merkle–Damgård**: mỗi khối `64` byte nén trực tiếp vào trạng thái `256` bit (`[u32; 8]`), và sau khối cuối cùng, toàn bộ `256` bit trạng thái đó được xuất thẳng làm đầu ra — chính việc phơi bày toàn bộ trạng thái nội bộ này tạo ra điểm yếu **tấn công mở rộng độ dài (*length-extension attack*)** nếu không băm kép `sha256d`.

**Keccak-256** (do Guido Bertoni, Joan Daemen, Michaël Peeters và Gilles Van Assche thiết kế) khắc phục nhược điểm đó từ gốc bằng **Cấu trúc Bọt biển (*Sponge Construction*)** xây trên một hoán vị khối khổng lồ có kích thước cố định **`1600` bit (`200` byte)** là **`Keccak-f[1600]`**:

- **Phân hoạch Trạng thái (`r + c = 1600` bit)**:
  Toàn bộ bộ nhớ trong của hoán vị được chia làm hai phần tách biệt:
  - **Tốc độ hút (*Rate*, $r$)**: `1088` bit $= \mathbf{136}$ **byte** (`17` từ `u64` đầu tiên `a[0..17]`). Dữ liệu đầu vào chỉ được phép trộn (XOR) vào vùng `Rate`, và đầu ra cũng chỉ được "vắt" ra từ vùng `Rate`.
  - **Dung lượng ẩn (*Capacity*, $c$)**: `512` bit $= \mathbf{64}$ **byte** (`8` từ `u64` còn lại `a[17..25]`). Vùng `Capacity` **không bao giờ** tiếp xúc trực tiếp với đầu vào và **không bao giờ** lộ ra ở đầu ra! Chính `512` bit dung lượng ẩn này chặn đứng hoàn toàn tấn công mở rộng độ dài (kẻ tấn công biết `keccak256(secret || m)` chỉ biết `256` bit đầu của `Rate`, hoàn toàn mù tịt về `1344` bit trạng thái ẩn còn lại trước lượt hoán vị tiếp theo) và đảm bảo độ an toàn $256$-bit chống tiền ảnh (*preimage*) cùng $128$-bit chống va chạm (*collision*, mức $\min(2^{n/2}, 2^{c/2}) = 2^{128}$ cho đầu ra $n = 256$ bit).

- **Bản đồ Mảng Phẳng `5 × 5` & Năm Bước Hoán vị Trong Mỗi Vòng (24 Vòng)**:
  Keccak xem `1600` bit trạng thái như một khối lập phương $5 \times 5 \times 64$ bit: `5` cột $x \in [0..5)$, `5` hàng $y \in [0..5)$, mỗi ô là một *lane* `u64` (`64` bit). Trong `code/ch73/src/main.rs`, mảng 2 chiều được trải phẳng thành `[u64; 25]` theo quy ước hàng ưu tiên: **`index(x, y) = x + 5 * y`** (bộ nạp dữ liệu giải mã từng đoạn 8 byte theo chuẩn **little-endian** bằng `u64::from_le_bytes`, trái ngược hoàn toàn với `to_be_bytes` của SHA-256!).

  Mỗi trong `24` vòng lặp (`RC.iter()`) thực hiện đúng `5` bước mang tên chữ cái Hy Lạp:
  1. **$\theta$ (Theta — Khuếch tán theo cột)**: Tính tổng XOR `bc[x]` của cả `5` lane trên mỗi cột $x$, sau đó XOR mỗi lane tại cột $x$ với `bc[(x + 4) % 5] ^ bc[(x + 1) % 5].rotate_left(1)`. Một bit thay đổi ở một lane sẽ nhanh chóng lan sang hai cột lân cận ngay trong vòng đầu.
  2. **$\rho$ (Rho — Xoay vòng trong lane)** và **$\pi$ (Pi — Hoán vị vị trí `(x, y)`)**: Xoay trái từng lane theo bảng hằng số tam giác `ROTC[i]` (mỗi lane có độ dịch bit riêng biệt trong `0..64`) đồng thời hoán đổi vị trí lane theo phép biến đổi tuyến tính $(x, y) \mapsto (y, (2x + 3y) \bmod 5)$ được lưu sẵn trong bảng chỉ số phẳng `PIL[i]`. Chú ý vị trí `a[0]` đứng yên qua mọi phép $\pi$, còn `24` lane còn lại dịch chuyển thành một chu trình đơn độ dài `24` (`let mut t = a[1]` rồi hoán chuyển liên hoàn)!
  3. **$\chi$ (Chi — Bước phi tuyến duy nhất)**: Cập nhật từng hàng `y` dài `5` lane theo công thức:
     $$a'[x, y] = a[x, y] \oplus \bigl(\neg a[(x + 1) \bmod 5, y] \land a[(x + 2) \bmod 5, y]\bigr)$$
     Đây là phép toán **bậc 2 đại số duy nhất** trong toàn bộ Keccak! Nếu thiếu bước $\chi$, toàn bộ $\theta, \rho, \pi, \iota$ đều chỉ là phép biến đổi tuyến tính trên trường $\mathbb{F}_2$, khiến việc đảo ngược hàm băm bằng khử Gauss chỉ mất vài mili-giây!
  4. **$\iota$ (Iota — Phá đối xứng giữa các vòng)**: `a[0] ^= rc` với hằng số vòng `RC[round]` (`24` số 64-bit sinh từ LFSR) để đảm bảo không tồn tại hai vòng nào giống hệt nhau và triệt tiêu mọi tính đối xứng tịnh tiến trên lưới $5 \times 5$.

- **Quy tắc Đệm `pad10*1`, ranh giới `135/136/137` byte & Bi kịch `0x01` vs `0x06`**:
  Trong đặc tả gốc của Keccak (**Keccak-256**, Ethereum), chuỗi byte đầu vào chỉ được đệm bằng quy tắc `pad10*1` — tức gắn bit `1`, theo sau bởi số lượng tối thiểu bit `0` ($\ge 0$) và kết thúc bằng một bit `1` ở cuối khối `136` byte (`RATE`). Vì Keccak quy ước **LSB-first trong từng byte**, bit `1` đầu tiên sau dữ liệu chính là byte **`0x01`**, còn bit `1` chốt cuối khối nằm ở bit cao nhất của byte cuối cùng tức phép `|= 0x80`!
  Ngược lại, khi chuẩn hóa **SHA3-256 (NIST FIPS 202)**, NIST chèn thêm `2` bit tách miền `01` trước `pad10*1` (tổng chuỗi bit gắn vào thành `011...1` theo LSB-first $\implies$ `0b0000_0110 = 0x06`!). Chỉ một sự khác biệt `0x01` vs `0x06` trên byte đầu tiên của phần đệm đủ làm toàn bộ chuỗi băm khác nhau một trời một vực:
  - `keccak256(b"")` = `c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470`
  - `sha3_256(b"")`  = `a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a`

  Hãy chú ý trường hợp biên cực kỳ tinh tế tại mốc **`135` so với `136` byte** trong `keccak256` (`code/ch73/src/main.rs` dòng 89–94):
  - Khi `data.len() == 135`: `padded.push(0x01)` đẩy độ dài lên đúng **`136` byte** (`136.is_multiple_of(136)` là `true`!). Vòng `while` không chạy lần nào, và lệnh cuối `padded[135] |= 0x80` gộp cả bit mở đầu lẫn bit kết thúc vào chung **một byte `0x81`** (`0x01 | 0x80`) — vừa khít **1 khối (`136` byte)**!
  - Khi `data.len() == 136`: `padded.push(0x01)` đẩy độ dài lên `137` byte, buộc vòng `while` phải bơm thêm **`135` byte `0x00`** lên tới **`272` byte (`2` khối)** rồi mới gắn `0x80` vào byte `271`! Nếu bạn cài đặt sai thứ tự `push(0x01)` và `while`, mọi dữ liệu ngắn như `""` hay `"abc"` vẫn khớp hoàn toàn nhưng dữ liệu dài đúng `135` hoặc `136` byte sẽ sai bét.

- **Suy dẫn Địa chỉ Ethereum (EOA, `CREATE` & `CREATE2`)**:
  Một tài khoản người dùng bình thường (**EOA**) bắt đầu từ khóa công khai secp256k1 không nén dài `64` byte `(X, Y)` (đã bỏ byte tiền tố `0x04`):
  $$\text{Address}_{\text{EOA}} = \text{keccak256}(\text{pubkey}_{64\text{B}})[12..32]$$
  Tức luôn lấy **20 byte cuối** (bỏ `12` byte đầu của mã băm `32` byte). Đối với hợp đồng thông minh, EVM cung cấp hai mã lệnh triển khai với tính tất định khác nhau:
  - **`CREATE`**: $\text{keccak256}(\text{rlp}([\text{sender}, \text{nonce}]))[12..32]$ — phụ thuộc `nonce` của người gửi tại thời điểm giao dịch được thực thi (chú ý `nonce == 0` mã hóa RLP thành chuỗi rỗng `0x80`), nên dễ bị lệch nếu một giao dịch khác của cùng ví chen vào trước.
  - **`CREATE2` (EIP-1014)**: $\text{keccak256}(\texttt{0xff} \parallel \text{sender}_{20\text{B}} \parallel \text{salt}_{32\text{B}} \parallel \text{keccak256}(\text{initcode})_{32\text{B}})[12..32]$ — tiền tố `0xff` tách miền tuyệt đối khỏi mọi danh sách RLP hợp lệ (vì trong RLP, byte `0xff` tương ứng danh sách dài hơn `55` byte cần thêm `8` byte độ dài, không bao giờ có tổng chiều dài đúng `85` byte như khung `CREATE2`!). Nhờ không phụ thuộc `nonce`, `CREATE2` cho phép **địa chỉ phản thực tế (*counterfactual address*)**: ví hoặc cầu nối chuỗi chéo biết chính xác địa chỉ hợp đồng và gửi tiền vào đó **trước khi** hợp đồng được triển khai lên chuỗi!

```text
SƠ ĐỒ BỘ NHỚ & DẤU VẾT BỌT BIỂN `keccak256` TRONG `code/ch73/src/main.rs`
───────────────────────────────────────────────────────────────────────────────────────────────

  STACK (`keccak256`)                               HEAP (`padded: Vec<u8>`)
  ┌──────────────────────────────────────────┐      ┌────────────────────────────────────────────┐
  │ data: &[u8] (ptr, len = 135 hoặc 136)    │      │ TH1 (len=135): [d0..d134, 0x81]            │
  │                                          │      │   └─ 135 + push(0x01) = 136!               │
  │ a: [u64; 25]  (200 byte trên Stack!)     │      │      padded[135] |= 0x80 → 0x81 (1 khối)   │
  │   ├─ Rate     a[0..17]  (136 B = 1088 b) │      │                                            │
  │   └─ Capacity a[17..25] ( 64 B =  512 b) │      │ TH2 (len=136): [d0..d135, 0x01, 0x00×135   │
  │ bc: [u64; 5]  (40 B scratchpad trong f)  │      │                 ..., 0x80] (272 B = 2 khối)│
  └──────────────────────────────────────────┘      └────────────────────────────────────────────┘
         ▲                                                          │
         │  Hấp thụ (Absorb): chỉ XOR vào `a[0..17]` theo LE        │
         └──────────────────────────────────────────────────────────┘
         │  Hoán vị 24 vòng `keccak_f(&mut a)`: θ → ρ → π → χ (phi tuyến) → ι
         ▼
  Vắt ra (Squeeze): lấy `a[0..4]` (32 byte đầu của Rate) theo `to_le_bytes()`:
  ┌──────────────┬──────────────┬──────────────┬──────────────┐
  │  a[0] (8 B)  │  a[1] (8 B)  │  a[2] (8 B)  │  a[3] (8 B)  │  ──► out: [u8; 32]
  └──────────────┴──────────────┴──────────────┴──────────────┘      (Capacity a[17..25] ẨN!)
```

---

### 2. Chữ ký Hàm 4-Byte (`selector`), Chủ đề Sự kiện (`topic0`) & Rủi ro Va chạm

Khi bạn gửi một giao dịch tới địa chỉ của hợp đồng ERC-20 như USDC (`0xA0b86991...`), bytecode EVM tại hợp đồng đó không tự biết tên hàm `transfer` hay `approve` bằng tiếng Anh. Trình biên dịch Solidity đặt một **bộ điều phối nhảy (*function dispatcher*)** ở đầu bytecode: nó đọc `4` byte đầu tiên của `calldata` (`CALLDATALOAD(0) >> 224`), so khớp với bảng hằng số 4-byte, rồi nhảy tới nhãn mã thực thi tương ứng.

Bốn byte đó được gọi là **chữ ký hàm (*function selector*)** — chính là `4` byte đầu của `keccak256(canonical_signature.as_bytes())`:

| Chữ ký chuẩn hóa (*Canonical Signature*) | Selector `4` byte | Vai trò trong chuẩn ERC-20 |
|---|---|---|
| `transfer(address,uint256)` | `0xa9059cbb` | Chuyển `amount` token tới địa chỉ `to` |
| `balanceOf(address)` | `0x70a08231` | Truy vấn số dư của một tài khoản (`eth_call` chỉ đọc) |
| `approve(address,uint256)` | `0x095ea7b3` | Cấp hạn mức chi tiêu cho hợp đồng DEX/Vault |
| `transferFrom(address,address,uint256)` | `0x23b872dd` | Chuyển token thay mặt chủ sở hữu qua hạn mức đã cấp |
| `totalSupply()` | `0x18160ddd` | Đọc tổng cung token đang lưu hành |

Để mọi công cụ từ Rust, Python đến trình duyệt tạo ra cùng một selector, chuỗi chữ ký **bắt buộc phải tuân thủ quy tắc chuẩn hóa tuyệt đối**:
1. **Không có bất kỳ khoảng trắng nào** sau dấu phẩy hoặc quanh ngoặc (`transfer(address,uint256)` $\to$ `a9059cbb`; thêm một dấu cách thành `transfer(address, uint256)` sinh ra mã hoàn toàn khác, khiến giao dịch gọi nhầm nhánh fallback hoặc bị hoàn tác `revert`!).
2. **Loại bỏ toàn bộ tên biến và chỉ thị lưu trữ** (`memory`, `calldata`, `indexed`) — chỉ giữ danh sách kiểu trần.
3. **Bung rộng bí danh kiểu**: `uint` bắt buộc viết thành `uint256`, `int` thành `int256`, kiểu `struct` mở thành bộ tuple `(kiểu1,kiểu2)`.

Khác với hàm thực thi, **chủ đề sự kiện (*event topic0*)** trong nhật ký `LOG` của EVM giữ **trọn vẹn `32` byte** của `keccak256("Transfer(address,address,uint256)")` (`0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef`) chứ không cắt xuống `4` byte. Sự khác biệt kích thước giữa `4` byte (`32` bit) và `32` byte (`256` bit) tạo nên một hố sâu ngăn cách về bảo mật:
- Với `topic0` (`32` byte), độ phức tạp tìm va chạm là $2^{128}$, bất khả thi về mặt vật lý trong vũ trụ hiện tại.
- Với `selector` (`4` byte), không gian chỉ có $2^{32} = 4\,294\,967\,296$ giá trị. Để tìm hai hàm trùng selector theo tấn công sinh nhật, số phép băm kỳ vọng chỉ khoảng $\sqrt{\frac{\pi}{2} \cdot 2^{32}} \approx 82\,137$ phép băm (chạy dưới `5` mili-giây trên CPU thông thường!); còn để tìm một tên hàm giả khớp đúng một selector mục tiêu cho trước (`2^{32}` phép thử), một GPU tầm trung có thể quét sạch không gian chỉ trong vài giây! Vì vậy, **tuyệt đối không bao giờ dùng 4-byte selector làm cơ chế phân quyền hoặc lọc bảo mật** (ví dụ cho phép gọi `execute()` chặn mỗi `transfer()` nhưng lại mở cửa cho một hàm lạ trùng 4-byte selector), và trong các hợp đồng Proxy phải tách biệt đường dẫn gọi của quản trị viên với người dùng cuối.

---

### 3. Đặc tả Mã hóa Solidity ABI: Ngăn 32-Byte, Mở rộng dấu Bù hai & Bẫy Offset Head–Tail

Khi EVM chạy `CALLDATALOAD(offset)`, nó luôn nạp đúng **32 byte (`256` bit)** vào đỉnh ngăn xếp máy ảo. Thiết kế phần cứng ảo này định hình toàn bộ **Đặc tả Mã hóa ABI (*Application Binary Interface*)** của Solidity: mọi tham số được đóng gói vào các **từ 32 byte** nối tiếp nhau, nhưng chia làm hai họ quy tắc hoàn toàn khác nhau dựa trên việc kiểu dữ liệu có biết trước kích thước tại thời điểm biên dịch hay không.

1. **Các kiểu tĩnh (`is_dynamic() == false`) — Ghi trực tiếp vào phần Đầu (*Head*)**:
   - `uint<M>` (`uint8`..`uint256`, như `AbiValue::Uint(u128)`): biểu diễn **big-endian, căn phải** trong ô `32` byte, các byte cao bên trái điền `0x00`. Ví dụ `Uint(1_000_000)` (`0xf4240`) nằm ở `w[29..32]`, `29` byte đầu là `0`.
   - `bool`: là trường hợp riêng của `uint8` (`false` $\to$ `0`, `true` $\to$ `1` ở byte cuối cùng `w[31]`).
   - `address` (`[u8; 20]`): **căn phải** vào `20` byte cuối (`o[12..32]`), với đúng **`12` byte `0x00` đệm ở bên trái** (`o[0..12]`).
   - `bytes32` (`[u8; 32]`): giữ nguyên cả `32` byte (lưu ý nhóm `bytes1..bytes31` cố định thì **căn trái**, đệm `0` bên phải — ngược chiều với `uint` và `address`!).
   - **`int<M>` (Số nguyên có dấu âm — `AbiValue::Int(i128)`)**: Đây là bẫy hay sai nhất khi tự viết mã hóa ABI. Một số âm như `-1` trong `int256` dùng biểu diễn **bù hai (*two's complement*) trên đủ `256` bit**, nghĩa là **toàn bộ `16` byte cao (`o[0..16]`) phải được mở rộng dấu (*sign-extended*) bằng `0xFF`**, chứ không phải `0x00`! Nếu vô tình đệm `0x00` lên phía trên `(*v as u128).to_be_bytes()`, giá trị `-1` (`0xFFFF...FFFF` trên `16` byte thấp) bị EVM giải mã thành số dương khổng lồ $+2^{128} - 1$ thay vì `-1`!

2. **Các kiểu động (`is_dynamic() == true`: `bytes`, `string`, `T[]`) — Cơ chế Hai vùng Đầu–Đuôi (*Head–Tail*)**:
   Vì không thể biết trước độ dài của một chuỗi `String` hay mảng `Vec<u128>` khi lập chỉ mục ô cố định, `abi_encode` tổ chức dữ liệu theo hai bộ đệm:
   - Vùng **`head`** có kích thước biết trước chính xác bằng `head_size = values.len() * 32` byte. Mỗi phần tử tĩnh ghi thẳng giá trị vào ô tương ứng; mỗi phần tử động chỉ đặt một **con trỏ vị trí (`offset`) dạng `uint256` (32 byte)** ghi nhận byte bắt đầu của dữ liệu thật nằm ở vùng `tail`: `offset = head_size + tail.len()`.
   - Vùng **`tail`** nối tuần tự các khối dữ liệu động ngay sau `head`. Mỗi khối `Bytes`/`Text` bắt đầu bằng `1` từ `32` byte ghi **độ dài tính bằng byte UTF-8** (cực kỳ chú ý: chuỗi `"xin chào"` trong tiếng Việt có `8` ký tự Unicode nhưng ký tự `'à'` chiếm `2` byte UTF-8 `0xC3 0xA0`, nên `s.as_bytes().len() == 9`, *không* được dùng `s.chars().count()`!), theo sau là các byte dữ liệu căn trái và đệm thêm `0x00` cho tròn bội số `32` byte (`while !v.len().is_multiple_of(32)`). Mảng `UintArray(m)` bắt đầu bằng từ `32` byte ghi số lượng phần tử `m.len()`, rồi nối liên tiếp từng phần tử `32` byte của mảng.

3. **Hai Bất biến An toàn Sống còn khi Mã hóa và Giải mã**:
   - **Gốc tọa độ của `offset` nằm ở ĐẦU VÙNG THAM SỐ (sau `4` byte selector), KHÔNG phải đầu `calldata`**: Khi `build_calldata` ghép `4` byte selector lên trước `abi_encode(values)`, toàn bộ các con trỏ `offset` bên trong vẫn giữ nguyên giá trị đo từ byte `0` của phần tham số (`offset = 96`, không phải `100`!). Tính sai gốc tọa độ `4` byte làm hợp đồng đọc lệch cả độ dài chuỗi lẫn dữ liệu thật.
   - **Kiểm tra bit đệm cao (*Dirty Padding Check*) & Chống cắt cụt tràn số khi Giải mã**: Khi nhận dữ liệu trả về từ `eth_call` hay đọc `calldata`, hàm `read_uint(data, index)` trong `code/ch73/src/main.rs` bắt buộc kiểm tra `d[..16].iter().any(|&b| b != 0)` trước khi ép sang `u128` — nếu bất kỳ bit cao nào khác `0` (tức giá trị `uint256` trên chuỗi vượt `u128::MAX`), hàm trả về `None` thay vì cắt cụt âm thầm làm mất hàng nghìn tỷ tỷ wei! Tương tự, `read_address` kiểm tra `d[..12].iter().any(|&b| b != 0)` để chặn dứt điểm dữ liệu rác trong `12` byte đệm.

```text
BỐ CỤC BỘ NHỚ & ĐÓNG GÓI ĐẦU–ĐUÔI `abi_encode(&[Uint(42), Text("xin chào"), Bool(true)])`
───────────────────────────────────────────────────────────────────────────────────────────────

  STACK (`abi_encode` & `build_calldata`)              HEAP (`head` + `tail` = 160 byte)
  ┌─────────────────────────────────────────┐          ┌───────────────────────────────────────────┐
  │ values: &[AbiValue] (len = 3)           │          │ [VÙNG HEAD: 3 × 32 = 96 byte]             │
  │ head_size = 3 * 32 = 96                 │          │  Ô 0 (0..32)  : 000…002a (Uint = 42)      │
  │                                         │          │  Ô 1 (32..64) : 000…0060 (offset = 96!)   │──┐
  │ Lúc xử lý Text("xin chào"):             │          │  Ô 2 (64..96) : 000…0001 (Bool = true)    │  │
  │   offset = head_size (96) + tail.len (0)│          ├───────────────────────────────────────────┤  │
  │   ghi 96 vào Ô 1; bơm 64 B vào `tail`   │          │ [VÙNG TAIL: 64 byte]                      │  │
  └─────────────────────────────────────────┘          │  Ô 3 (96..128): 000…0009 (len = 9 byte!)  │◄─┘
                                                       │  Ô 4 (128..160):                          │
  KHI `build_calldata("foo(uint256,..)",..)`           │   [78 69 6e 20 63 68 c3 a0 6f | 00×23]    │
  GẮN 4 BYTE SELECTOR LÊN ĐẦU:                         │    "x  i  n     c  h  à     o"  đệm 0     │
  ┌──────────┬─────────────────────────────────────┐   └───────────────────────────────────────────┘
  │ 4 B sel  │  Vùng tham số (byte 0 ở đây!)       │
  └──────────┴─────────────────────────────────────┘
       ▲         └── Ô 1 vẫn giữ offset = 96 (0x60), TUYỆT ĐỐI KHÔNG cộng thêm 4 thành 100!
       └─ Bỏ qua 4 byte này khi truyền `&calldata[4..]` cho `read_uint` / `read_address`.
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự trả lời ba câu hỏi kiểm chứng trực giác về Keccak-256, chữ ký hàm và mã hóa ABI trước khi chuyển sang RLP:

1. Giả sử một thư viện tự chế quên thực hiện bước nối byte `0x01` trước vòng đệm `0x00` cho trường hợp đầu vào có độ dài chia hết cho `136`, hoặc đổi nhầm `0x01` thành `0x06`. Với đầu vào `"transfer(address,uint256)"`, hàm `selector` có báo lỗi biên dịch hay panic không, và kết quả `0xa9059cbb` có xuất hiện không?
2. Bạn gọi `abi_encode(&[AbiValue::Text("a".into()), AbiValue::UintArray(vec![10, 20])])`. Tổng độ dài mảng byte đầu ra là bao nhiêu byte, và hai con trỏ `offset` ở Ô `0` và Ô `1` mang giá trị lần lượt là bao nhiêu?
3. Một hợp đồng Solidity trả về một giá trị `uint256` có `d[15] = 0x01` và `d[16..32]` toàn `0` (tức đúng bằng $2^{128}$). Tại sao việc dùng `read_uint(&ret, 0)` trả về `None` trong `ch73` lại an toàn hơn hẳn việc chỉ lấy `u128::from_be_bytes(d[16..].try_into().unwrap())`?

- **Phân tích**:
  1. Chương trình biên dịch trơn tru và chạy không hề panic! Nhưng đầu ra của `keccak256` với `0x06` hoàn toàn khác biệt (~50% bit đổi), nên `selector("transfer(address,uint256)")` sẽ không bao giờ ra `0xa9059cbb` (mà ra giá trị tương ứng SHA3-256). Trên thực tế, mọi giao dịch bạn gửi tới hợp đồng ERC-20 dùng selector sai này đều không khớp nhánh nào trong bộ điều phối EVM và sẽ kích hoạt `fallback()` hoặc `revert()`, đốt sạch gas mà không chuyển nổi 1 wei token.
  2. Có `2` tham số đều là kiểu động, nên `head_size = 2 * 32 = 64` byte.
     - Phần tử 0 (`Text("a")`) đặt `offset = 64` vào Ô `0`, và phần `tail` của nó gồm `32` byte độ dài (`1`) + `32` byte dữ liệu (`'a'` đệm `31` byte `0`) = **`64` byte**.
     - Phần tử 1 (`UintArray([10, 20])`) ghi `offset = head_size + tail.len() = 64 + 64 = 128` vào Ô `1`, và phần `tail` của nó gồm `32` byte độ dài (`2`) + `2 * 32` byte phần tử = **`96` byte**.
     - Tổng cộng: $64 + 64 + 96 = \mathbf{224}$ **byte**, Ô `0` = `64`, Ô `1` = `128`.
  3. Bởi vì số $2^{128}$ (`≈ 3,4 × 10³⁸` wei) nếu bị cắt cụt âm thầm `16` byte cao để chỉ đọc `16` byte thấp `d[16..32]` sẽ biến thành số **`0`**! Trong một bot giao dịch DeFi hoặc bộ kiểm tra số dư thanh khoản, việc đọc nhầm $2^{128}$ thành `0` có thể làm bot hiểu sai hoàn toàn lượng dự trữ của bể AMM và ra quyết định hoán đổi gây thua lỗ trắng. Kiểm tra `d[..16].iter().any(|&b| b != 0)` ép lập trình viên dùng kiểu `U256` đầy đủ (như `alloy_primitives::U256`) nếu muốn xử lý số lớn hơn `u128::MAX`.

</details>

---

### 4. Mã hóa RLP (Recursive Length Prefix): Tính Song ánh & Tối giản Số nguyên

Nếu ABI sinh ra để hợp đồng EVM đọc tham số theo từ `32` byte nhanh nhất, thì **RLP (*Recursive Length Prefix*)** là định dạng tuần tự hóa nhị phân tối giản của Ethereum dùng cho **tất cả các cấu trúc đồng thuận cấp giao thức**: giao dịch, tiêu đề khối, danh sách Ommers, và các nút bên trong cây trạng thái *Modified Merkle Patricia Trie*.

Cái đẹp toán học của RLP nằm ở chỗ nó loại bỏ hoàn toàn khái niệm kiểu dữ liệu phức tạp (không có `int`, `float`, `string`, `bool`, `struct`): **chỉ tồn tại đúng hai nguyên thủy là chuỗi byte thô (`Rlp::Bytes(Vec<u8>)`) và danh sách lồng nhau (`Rlp::List(Vec<Rlp>)`)**. Quy tắc đóng gói mọi cấu trúc bất kỳ được nén gọn trong đúng `5` nhánh không giao nhau dựa trên byte tiền tố đầu tiên (*tag byte*):

| Phạm vi byte đầu tiên | Dạng dữ liệu được mã hóa | Công thức mã hóa chính xác | Ví dụ chuẩn từ Yellow Paper / `ch73` |
|---|---|---|---|
| **`0x00 ..= 0x7f`** | Chuỗi có đúng `1` byte với giá trị `< 128` | Ghi trực tiếp chính byte đó (`[b]`), không cần tiền tố | `[0x0f]` $\to$ `0f`; số `15` $\to$ `0f` |
| **`0x80 ..= 0xb7`** | Chuỗi byte dài `L` trong `[0..=55]` (trừ 1 byte `< 0x80`) | `[0x80 + L] \|\| data` (chuỗi rỗng `[]` cho ra `0x80`) | `""` $\to$ `80`; `"dog"` $\to$ `83646f67`; `1024` $\to$ `820400` |
| **`0xb8 ..= 0xbf`** | Chuỗi byte dài `L >= 56` | `[0xb7 + len_of_len] \|\| L_be_bytes \|\| data` | `100` chữ `'a'` $\to$ `b8 64` + `100` byte |
| **`0xc0 ..= 0xf7`** | Danh sách có tổng payload mã hóa dài `L` trong `[0..=55]` | `[0xc0 + L] \|\| concat(items)` (`[]` cho ra `0xc0`) | `[]` $\to$ `c0`; `["cat","dog"]` $\to$ `c8 83636174 83646f67` |
| **`0xf8 ..= 0xff`** | Danh sách có tổng payload mã hóa dài `L >= 56` | `[0xf7 + len_of_len] \|\| L_be_bytes \|\| concat(items)` | Giao dịch lớn có `data` dài $\ge 56$ byte |

Tại sao tác giả Gavin Wood phải đặt ra **ba ràng buộc tối giản bắt buộc** khi thiết kế RLP trong *Ethereum Yellow Paper* (Phụ lục B)?
1. **Byte đơn `< 0x80` cấm dùng tiền tố `0x81`**: Một byte có giá trị `0x05` chỉ được phép viết là `[0x05]`. Dạng `[0x81, 0x05]` bị xem là bất hợp lệ vì dư 1 byte tiền tố.
2. **Độ dài `< 56` cấm dùng dạng độ dài dài (`0xb8..` / `0xf8..`), và độ dài dài cấm có số `0` thừa ở đầu**: Ngưỡng cắt tại `55` (vì `0x80 + 55 = 0xb7`, còn `0xb7 + 8 = 0xbf` vừa khít `8` byte cho độ dài `64`-bit trước khi chạm `0xc0` của Danh sách!) được thiết kế khéo léo để lấp kín toàn bộ không gian `256` giá trị của byte đầu tiên mà không có khe hở hay chồng lấn nào!
3. **Số nguyên không dấu phải mã hóa big-endian tối giản — và số `0` là CHUỖI RỖNG `0x80`, KHÔNG PHẢI `0x00`**:
   Quan sát hàm `Rlp::uint(v: u128)` trong `code/ch73/src/main.rs` (dòng 307–314):
   ```text
   v = 0    ──► Rlp::Bytes(vec![])        ──► 0x80  (KHÔNG PHẢI 0x00!)
   v = 15   ──► Rlp::Bytes(vec![0x0f])    ──► 0x0f  (< 0x80 nên đi thẳng 1 byte)
   v = 255  ──► Rlp::Bytes(vec![0xff])    ──► 0x81 0xff (1 byte nhưng >= 0x80 nên cần 0x81)
   v = 1024 ──► Rlp::Bytes(vec![0x04,0x00])──► 0x82 0x04 0x00 (cắt hết 14 byte 0 đầu của u128!)
   ```
   Bởi vì theo định nghĩa hàm `Rlp::uint`, mọi số nguyên `v` phải loại bỏ toàn bộ byte `0x00` dẫn đầu để thành dạng tối giản. Khi `v == 0`, dãy byte tối giản còn lại có **0 byte**, tức là chuỗi rỗng `vec![]`, và chuỗi rỗng khi gọi `Rlp::encode()` ra **`0x80`**! Nếu một lập trình viên quên trường hợp `v == 0` và mã hóa thành `Rlp::Bytes(vec![0x00])`, đầu ra sẽ là `0x00` thay vì `0x80` — hoàn toàn sai chuẩn giao thức!

Tất cả ba ràng buộc trên hợp lại bảo đảm tính chất tối thượng của RLP: **Song ánh (*Canonical Bijection*)**. Mỗi giá trị logic trong Ethereum (một giao dịch `Tx1559`, một khối, một cặp khóa-giá trị MPT) chỉ có **một biểu diễn byte hợp lệ duy nhất** và ngược lại — triệt tiêu hoàn toàn nguy cơ hai nút mạng tạo hai mã băm giao dịch `keccak256` khác nhau cho cùng một giao dịch.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống góc cạnh thường gây lỗi khi cài đặt RLP:

1. Một hợp đồng vừa thực hiện chuyển `0 ETH` (`value = 0`) để gọi hàm trên chuỗi, và `to` được đặt thành `None` (tạo hợp đồng mới). Trong mảng RLP của `Tx1559`, trường `to` và trường `value` sẽ được mã hóa thành byte gì, và làm sao EVM phân biệt được `to: None` với trường hợp gửi tiền tới địa chỉ không (`0x0000...0000` dài `20` byte)?
2. Một danh sách RLP gồm hai phần tử có tổng kích thước payload mã hóa đúng bằng `55` byte. Byte đầu tiên của danh sách là bao nhiêu? Nếu thêm `1` byte vào phần tử cuối khiến payload lên `56` byte, header ở đầu danh sách thay đổi thành các byte nào?
3. Trong hàm `Rlp::prefix(length, base)` ở `code/ch73/src/main.rs` dòng 298 (`let skip = b.iter().position(|&x| x != 0).unwrap();`), tại sao lệnh `.unwrap()` ở đây **không bao giờ có thể panic**?

- **Phân tích**:
  1. Cả `to: None` lẫn `value: 0` đều đi qua `Rlp::Bytes(vec![])` và biến thành cùng một byte **`0x80`**! Nhưng khi gửi tới địa chỉ `0x0000...0000` (địa chỉ đốt / *zero address* dài `20` byte), `Some([0u8; 20])` mã hóa thành tiền tố `0x80 + 20 = 0x94` theo sau bởi **`20` byte `0x00`** (`21` byte tổng cộng) — khác hẳn `0x80` (`1` byte) của `to: None` (tạo hợp đồng mới)! Nhờ cơ chế tách rạch ròi độ dài này, một giao dịch tạo hợp đồng mới không bao giờ bị nhầm với giao dịch gửi tới địa chỉ `0x000...000`.
  2. Khi payload dài `55` byte (`< 56`), danh sách dùng định dạng ngắn: chỉ `1` byte header là `0xC0 + 55 = 0xF7` (`247`). Khi payload tăng lên `56` byte (`0x38`), định dạng chuyển sang dạng dài: số `56` cần `1` byte để biểu diễn, nên header gồm **`2` byte**: `0xF7 + 1 = 0xF8` theo sau bởi `0x38`! Chú ý sự liên tục tuyệt đẹp: `0xF7` (dạng ngắn 55 byte) nối tiếp ngay sát `0xF8` (dạng dài 56+ byte).
  3. Bởi vì dòng `298` nằm trong nhánh `else` của `if length < 56`. Điều đó bảo đảm chắc chắn về mặt toán học là `length >= 56 > 0`. Vì `length != 0`, mảng `length.to_be_bytes()` chắc chắn chứa ít nhất một byte khác `0`, nên `.position(|&x| x != 0)` luôn trả về `Some(...)`!

</details>

---

### 5. Giao dịch EIP-1559 (`0x02`), Kinh tế học Phí Gas & Kiến trúc Alloy `sol!`

Trước năm 2021, toàn bộ giao dịch Ethereum chỉ có một định dạng RLP duy nhất (*Legacy Type 0*). Mỗi lần mạng muốn bổ sung trường mới (như danh sách truy cập `access_list` hay cấu trúc phí hai phần) đều đối mặt bài toán phân biệt với giao dịch cũ vốn luôn bắt đầu bằng byte danh sách RLP (`>= 0xC0`). **EIP-2718** giải quyết dứt điểm bài toán mở rộng bằng khái niệm **Phong bì Giao dịch Định kiểu (*Typed Transaction Envelope*)**:
$$\text{TransactionPayload} = \text{TransactionType}_{1\text{B}} \parallel \text{Payload}$$
Vì bất kỳ giao dịch Legacy nào cũng mở đầu bằng tiền tố danh sách RLP (`>= 0xC0`), mọi byte loại giao dịch mới nằm trong khoảng `0x00 ..= 0x7f` hoàn toàn phân biệt được không bao giờ nhập nhằng! Cụ thể:
- `0x01`: EIP-2930 (thêm `access_list`).
- **`0x02`: EIP-1559** (giao dịch tiêu chuẩn hiện nay).
- `0x03`: EIP-4844 (giao dịch mang *Blob* cho Rollup L2).

Đối với **EIP-1559 (`Tx1559`)**, tải trọng không dấu dùng để băm và ký số (`signing_payload` trong `code/ch73/src/main.rs`) gồm đúng `9` trường RLP đặt sau byte `0x02`:
$$\texttt{0x02} \parallel \text{RLP}([\text{chain\_id},\; \text{nonce},\; \text{max\_priority\_fee},\; \text{max\_fee},\; \text{gas\_limit},\; \text{to},\; \text{value},\; \text{data},\; \text{access\_list}])$$
(Khi phát tán lên mạng sau khi ký ECDSA trên đường cong `secp256k1`, giao dịch hoàn chỉnh chỉ nối thêm `3` trường chữ ký `y_parity`, `r`, `s` vào cuối danh sách RLP trước khi băm toàn bộ để lấy `tx_hash`). Trong `Tx1559`, người gửi cần bảo vệ nghiêm ngặt hai bất biến sống còn:
1. **Khóa chữ ký toàn phần**: Mọi trường từ `chain_id` (chống tấn công phát lại xuyên chuỗi như Replay sang testnet/fork khác — EIP-155), `nonce` (chống phát lại trên cùng chuỗi), giá trần phí, đến `to`, `value`, `data` đều phải đi qua `signing_hash = keccak256(&signing_payload())`. Nếu bỏ sót bất kỳ trường nào, kẻ trung gian có thể sửa giá trị đó mà chữ ký ECDSA vẫn hợp lệ (như bài kiểm thử `changing_any_field_changes_the_hash` chứng minh).
2. **Chi phí khóa tối đa & Giá gas thực trả (`effective_gas_price`)**:
   - Trước khi đưa giao dịch vào mempool, ví và nút mạng phải kiểm tra số dư khả dụng của tài khoản $\ge \text{max\_cost} = \text{value} + \text{max\_fee} \times \text{gas\_limit}$, vì ở thời điểm ký chưa ai biết trước khối nào sẽ nhận giao dịch.
   - Khi một trình xác thực đóng gói giao dịch vào khối có phí cơ sở **`base_fee`**, lượng phí đơn vị gas thực sự bị trừ của người dùng là:
     $$p_{\text{eff}} = \begin{cases} \text{None (Không hợp lệ trong khối này)} & \text{nếu } \text{base\_fee} > \text{max\_fee} \\ \text{base\_fee} + \min\bigl(\text{max\_priority\_fee},\; \text{max\_fee} - \text{base\_fee}\bigr) & \text{nếu } \text{base\_fee} \le \text{max\_fee} \end{cases}$$
   - Trong số tiền $p_{\text{eff}} \times \text{gas\_used}$ người dùng thực trả: phần **`base_fee * gas_used` bị đốt vĩnh viễn** khỏi tổng cung ETH (triệt tiêu động cơ để thợ đào/validator tự bơm khối rác nhằm đẩy `base_fee` lên trục lợi), còn trình xác thực/xây khối chỉ nhận đúng phần **tiền bo (`tip * gas_used`)**! Chú ý trường hợp biên khi `base_fee > max_fee`: giao dịch **không được phép** tính giá theo `base_fee` (vì làm thế vi phạm lời hứa bảo vệ trần `max_fee` của người dùng); nó bị từ chối ở khối hiện tại (`None`) và tiếp tục chờ trong mempool tới khi `base_fee` hạ nhiệt.

#### Từ Thủ công `Erc20` trong `ch73` đến Macro `alloy::sol!` ngoài Thực tế

Ở cuối `code/ch73/src/main.rs`, cấu trúc `Erc20` bọc các chuỗi chữ ký hàm thành phương thức Rust có kiểu tĩnh (`transfer(to: Address, quantity: u128)`). Đây chính xác là nguyên lý cốt lõi của **`alloy-rs`** — bộ thư viện Ethereum thế hệ mới bằng Rust thay thế `ethers-rs` (được tích hợp sâu trong `reth` và `foundry`). Khi bạn viết trong dự án thực tế với `alloy`:

```rust,ignore
// Mã minh họa API thực tế của crate ngoài `alloy` (cần phụ thuộc Cargo ngoài):
use alloy::{primitives::{Address, U256}, sol};

sol! {
    #[sol(rpc)]
    interface IERC20 {
        function transfer(address to, uint256 amount) external returns (bool);
        event Transfer(address indexed from, address indexed to, uint256 value);
    }
}
```

Tại thời điểm biên dịch (qua macro thủ tục `syn`/`quote` như ta học ở [Chương 23](./chuong_23.md)–[Chương 24](./chuong_24.md)), `sol!` phân tích cú pháp giao diện Solidity và sinh tự động mã nguồn Rust làm đúng các công việc mà bạn vừa tự tay cài đặt trong `ch73`:
- Tính sẵn **tại lúc biên dịch** hằng số `SELECTOR: [u8; 4] = [0xa9, 0x05, 0x9c, 0xbb]` cho `transferCall` và `SIGNATURE_HASH` cho `Transfer` (không tốn CPU tính Keccak lúc chạy!).
- Sinh các struct tham số định kiểu mạnh (`transferCall { to: Address, amount: U256 }`) cài trait `SolCall`, đóng gói đúng quy tắc Head–Tail 32 byte vào `calldata` và giải mã an toàn giá trị trả về (kiểm tra sạch vùng đệm cao và xử lý số nguyên 256-bit `U256`).
- Chặn đứng ngay lỗi gõ nhầm dấu cách trong chuỗi chữ ký hàm hay truyền lộn thứ tự `(u128, Address)` thay cho `(Address, u128)` ngay trong bước kiểm tra kiểu của `rustc`!

```text
DẤU VẾT THỰC THI `Tx1559` & PHÂN TÁCH PHÍ EIP-1559 (`max_fee = 100`, `tip = 2` gwei)
───────────────────────────────────────────────────────────────────────────────────────────────

  1. TẢI TRỌNG KÝ (`tx.signing_payload()`):
     ┌──────┬──────┬─────────────────────────────────────────────────────────┐
     │ 0x02 │ 0xF8 │ [chain_id=1, nonce=42, tip=2g, max=100g, gas=65k,       │
     │      │ 0x6D │  to=0xA0b8..eB48, value=0, data=(68 B calldata), [] ]   │
     └──────┴──────┴─────────────────────────────────────────────────────────┘
     (Tổng 112 byte: 1 B type + 2 B RLP list prefix + 109 B payload → băm `keccak256`!)

  2. PHÂN TÁCH PHÍ THỰC TRẢ `effective_gas_price(base_fee)` THEO BỐN KỊCH BẢN MẠNG:
     • base =  10 gwei: headroom = 90  → tip = min(2, 90) = 2  → trả 12 gwei (10 ĐỐT | 2 BO)
     • base =  50 gwei: headroom = 50  → tip = min(2, 50) = 2  → trả 52 gwei (50 ĐỐT | 2 BO)
     • base =  99 gwei: headroom =  1  → tip = min(2,  1) = 1  → trả 100 gwei (99 ĐỐT | 1 BO ← bị ép!)
     • base = 120 gwei: 100.checked_sub(120) = None           → BỊ LOẠI KHỎI KHỐI (bảo vệ trần!)
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng ba tình huống thiết kế xoay quanh EIP-1559 và `Tx1559`:

1. Một người dùng đặt `max_fee = 100 gwei` và `max_priority_fee = 2 gwei`. Tại sao trình xây khối (block builder) có thể muốn nhận giao dịch này khi `base_fee = 50 gwei`, nhưng lại **miễn cưỡng hơn** khi `base_fee = 99 gwei` dù cả hai trường hợp giao dịch đều hợp lệ?
2. Giả sử tại khối `N`, `base_fee` đang ở mức `40 gwei` và nhu cầu thị trường bùng nổ khiến cả `10` khối liên tiếp (`N+1 ..= N+10`) đều đầy `100%` dung lượng gas tối đa (mỗi khối tăng `+12,5%`, tức nhân `9/8`). Nếu bạn đặt `max_fee = 100 gwei`, giao dịch của bạn có còn đủ điều kiện đưa vào khối tại `N+10` không?
3. Tại sao hàm `Tx1559::max_cost(&self)` trong `code/ch73/src/main.rs` lại nhân `max_fee * gas_limit` thay vì `effective_gas_price * gas_limit`? Trong ứng dụng thực tế nhận đầu vào từ người dùng mạng lạ, biểu thức `self.value + self.max_fee * self.gas_limit as u128` còn cần cẩn trọng điều gì về mặt số học Rust?

- **Phân tích**:
  1. Ở `base_fee = 50 gwei`, trình xây khối nhận trọn vẹn `2 gwei/gas` tiền bo; nhưng ở `base_fee = 99 gwei`, vì trần `max_fee` chỉ còn dư `headroom = 100 - 99 = 1 gwei`, tiền bo bị bóp xuống còn một nửa (`1 gwei/gas`), nên trình xây khối sẽ ưu tiên các giao dịch khác trả tiền bo đầy đủ `2+ gwei/gas` trước!
  2. Tính theo hàm mũ: $40 \times (1{,}125)^{10} \approx 40 \times 3{,}2473 \approx \mathbf{129{,}89}$ **gwei** $> 100$ gwei! Do đó tại khối `N+10`, `effective_gas_price` trả về `None` — giao dịch bị treo lại ở mempool cho tới khi cơn sốt dịu xuống hoặc bạn gửi giao dịch thay thế cùng `nonce` tăng cả `max_fee` lẫn `max_priority_fee`.
  3. Tại thời điểm kiểm tra số dư ví trước khi khai thác, chưa ai biết `base_fee` của khối sẽ chứa giao dịch là bao nhiêu (nó còn có thể tăng qua nhiều khối), nên ví và nút Ethereum bắt buộc phong tỏa đủ ngân sách kịch trần `value + max_fee * gas_limit` để bảo đảm tài khoản không bao giờ âm tiền nếu trúng khối phí cao. Ngoài ra, nếu `max_fee` nhận trực tiếp từ JSON-RPC không tin cậy (ví dụ giá trị cực lớn gần `u128::MAX`), phép `*` và `+` trần có thể panic tràn số ở debug hoặc wrap sai ở release — trong sản xuất ta nên dùng `.checked_mul(...)` và `.checked_add(...)` (trả `Option<u128>` hoặc `Result`).

</details>

---

### 6. Đối chiếu Liên ngôn ngữ (`C/C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Cùng giải quyết bài toán xây dựng ngăn xếp Ethereum — hoán vị Keccak-256, mã hóa ABI 32-byte, tuần tự hóa RLP song ánh và định giá EIP-1559 — bốn hệ sinh thái ngôn ngữ phổ biến (`C/C++`, `Python`, `Go` và `Rust 2024`) cho thấy sự đánh đổi rất rõ ràng giữa tốc độ thực thi, an toàn kiểu tĩnh và rủi ro sai sót ở ranh giới byte:

| Khía cạnh kỹ thuật | `C / C++` (`evmone` / `intx`) | `Python` (`web3.py` / `eth-abi`) | `Go` (`go-ethereum` / `geth`) | `Rust 2024` (`alloy-rs` / `reth` / `ch73`) |
|---|---|---|---|---|
| **Keccak-256 & Hoán vị bit** | Tốc độ tối đa nhờ tối ưu SIMD/Assembly, nhưng thao tác mảng trạng thái thô `[25]uint64` và ép con trỏ endian dễ vấp *UB* hoặc đọc quá biên buffer. | Dễ gọi nhầm giữa `hashlib.sha3_256` (chuẩn `0x06` của NIST!) với `eth_hash.keccak`; vòng lặp thuần Python chậm hơn hàng trăm lần nên buộc bọc thư viện C (`pycryptodome`). | Phân tách tường minh `sha3.NewLegacyKeccak256()` vs `sha3.New256()` trong `golang.org/x/crypto`; nhưng vẫn dựa vào slice động cấp phát trên heap nhiều lần. | **Không cần `unsafe`**, `u64::from_le_bytes` / `rotate_left` ánh xạ thẳng ra chỉ thị phần cứng (`ROL` trên x86), vừa an toàn bộ nhớ tuyệt đối vừa đạt tốc độ ngang C. |
| **Số nguyên lớn 256-bit & Bù hai ABI** | Không có kiểu `uint256` chuẩn trong ngôn ngữ; phải tự cài thư viện `intx` và cẩn thận tránh dịch bit âm có dấu (*UB* trong C++!). | Kiểu `int` độ chính xác vô hạn rất tiện viết prototype, nhưng dễ quên cắt hoặc kiểm tra tràn miền 256-bit / bù hai khi xuất ra đúng `32` byte. | Dùng `math/big.Int`: cấp phát động trên Heap cho mọi phép tính phí wei/gas, dễ làm tăng áp lực bộ dọn rác (GC) trong bot HFT/MEV chạy vòng lặp nóng. | Kiểu ngăn xếp **`[u8; 32]`** / `U256` nằm gọn trên Stack (không cấp phát Heap, không GC); mở rộng dấu bù hai qua `if *v < 0 { [0xFF; 32] }` tường minh và tất định. |
| **Mã hóa ABI & Ràng buộc Kiểu** | Phải giải mã từ byte thô hoặc sinh mã rời; không có cơ chế macro hợp nhất chặt vào hệ thống kiểu như `sol!`. | Mọi chữ ký hàm và kiểu tham số truyền bằng **chuỗi/tuple động lúc chạy** — truyền nhầm thứ tự `(amount, address)` hay gõ thừa dấu cách chỉ nổ lỗi khi gọi RPC thật! | Dùng `abigen` sinh mã Go từ tệp JSON ABI rời (cần bước build ngoài, tách khỏi code Go); `interface{}` / `any` vẫn có nguy cơ lỗi kiểu lúc chạy. | **Macro thủ tục `alloy::sol!`** đọc trực tiếp cú pháp Solidity ngay trong mã Rust, tính trước `SELECTOR` lúc biên dịch và kiểm kiểu tham số tĩnh $100\%$. |
| **RLP & An toàn Giải mã Dữ liệu Lạ** | Nhanh nhưng rủi ro kinh điển *buffer over-read* / *integer overflow* khi tính `hdr + len` từ tiêu đề RLP dài bị kẻ tấn công làm giả. | An toàn ngoại lệ (`DecodingError`), nhưng tốn chi phí cấp phát đối tượng Python lớn khi giải mã hàng nghìn giao dịch mempool mỗi giây. | Gói `rlp` trong `geth` rất trưởng thành nhờ reflection/code-gen, nhưng `reflect` tốn chi phí lúc chạy và có bẫy cấp phát slice lồng nhau. | `checked_add` + lát cắt `&[u8]` kiểm tra biên tại mọi bước giải mã RLP; `read_uint`/`read_address` trả `Option` ép người dùng xử lý tràn `u128` và đệm bẩn. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng thư viện SHA-3 chuẩn NIST hoặc bỏ qua đối chiếu vector bên ngoài cho Keccak-256**:
   - ❌ **Đối mẫu**: Cài `keccak256` với byte đệm `0x06` (hoặc nhập một crate `sha3` chuẩn NIST mà quên chọn `Keccak256`), chỉ kiểm tra nội bộ bằng hiệu ứng tuyết lở hoặc tự băm rồi tự so với chính mình. Kết quả trông rất "ngẫu nhiên" nhưng sai toàn bộ địa chỉ và selector trên mainnet.
   - ✅ **Chuẩn mực**: Dùng đúng byte miền `0x01`, kiểm chứng trực tiếp bằng các vector công khai độc lập (`keccak256(b"") == c5d246...`, `selector("transfer(address,uint256)") == a9059cbb`, `Transfer` `topic0 == ddf252ad...`) và kiểm tra ranh giới khối `135/136/137` byte.
2. **Viết chuỗi chữ ký hàm có khoảng trắng hoặc gõ lặp chữ ký ở nhiều nơi**:
   - ❌ **Đối mẫu**: Gọi `selector("transfer(address, uint256)")` (dư một dấu cách sau dấu phẩy) hoặc nhúng chuỗi `"transfer(address,uint256)"` rải rác bằng tay kèm tham số `AbiValue` rời rạc không kiểm kiểu.
   - ✅ **Chuẩn mực**: Chuẩn hóa tuyệt đối chữ ký không dấu cách (`uint` $\to$ `uint256`) và đóng gói thành các phương thức định kiểu mạnh như `Erc20::transfer(&self, to: Address, quantity: u128)` (hoặc `alloy::sol!` trong dự án thật) để trình biên dịch bắt mọi sai lệch tham số.
3. **Tính `offset` kiểu động từ đầu `calldata` và đo độ dài chuỗi bằng `.chars().count()`**:
   - ❌ **Đối mẫu**: Cộng thêm `4` byte của selector vào `offset` (`let offset = 4 + head_size + tail.len()`) và ghi `s.chars().count()` vào ô độ dài của `AbiValue::Text`, làm hỏng toàn bộ chuỗi UTF-8 đa byte như tiếng Việt `"xin chào"` (`8` ký tự nhưng `9` byte UTF-8!).
   - ✅ **Chuẩn mực**: Luôn tính `offset = head_size + tail.len()` tính từ đầu vùng tham số, và mã hóa độ dài chuỗi bằng đúng `s.as_bytes().len()` (đệm tròn bội số `32` byte).
4. **Cắt cụt `uint256` âm thầm, bỏ qua đệm bẩn ABI, hoặc cho phép RLP số `0` thành `0x00`**:
   - ❌ **Đối mẫu**: Giải mã `uint256` bằng cách đọc thẳng `16` byte cuối `d[16..32]` mà không nhìn `d[..16]`, hoặc viết `Rlp::uint(0)` thành `Rlp::Bytes(vec![0])` khiến RLP ra `0x00` thay vì `0x80`.
   - ✅ **Chuẩn mực**: Trả về `Option` / `Result` và từ chối ngay khi `d[..16]` khác `0` (`read_uint`) hay `d[..12]` có rác (`read_address`); chuẩn hóa `Rlp::uint(0)` thành `Rlp::Bytes(vec![])` $\to$ `0x80` và loại bỏ toàn bộ byte `0` dẫn đầu để bảo toàn tính song ánh.
5. **Trả về `base_fee` khi `base_fee > max_fee` trong hàm tính phí EIP-1559**:
   - ❌ **Đối mẫu**: Viết `base_fee + max_priority_fee.min(max_fee.saturating_sub(base_fee))` — khi `base_fee = 200 gwei` vượt trần `max_fee = 100 gwei`, `saturating_sub` ra `0` và hàm trả về `200 gwei`, vi phạm thô bạo trần phí người dùng đã ký!
   - ✅ **Chuẩn mực**: Dùng `self.max_fee.checked_sub(base_fee)?` để hàm `effective_gas_price` trả về `Option<u128>`, phát tín hiệu `None` rõ ràng khi giao dịch không hợp lệ trong khối có `base_fee` quá cao.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc một tệp mã nguồn gần một nghìn dòng cùng một lúc, năm thí nghiệm độc lập dưới đây chia tách năm tầng lõi của Ethereum tooling thành năm chương trình Rust 2024 thuần `std` ngắn gọn, biên dịch và chạy ngay được từng phần. Toàn bộ phiên bản tích hợp hoàn chỉnh của cả năm tầng cùng `31` bài kiểm thử nằm trong crate [code/ch73/src/main.rs](./code/ch73/src/main.rs).

### Thí nghiệm 1: Keccak-256 (`0x01`) vs NIST SHA3-256 (`0x06`), Biên `135/136/137` Byte & Tuyết lở

Thí nghiệm đầu tiên tự cài đặt lõi hoán vị `Keccak-f[1600]` (`24` vòng $\theta, \rho, \pi, \chi, \iota$), tham số hóa byte tách miền `domain_byte` để chứng minh sự khác biệt hoàn toàn giữa `0x01` (Keccak-256 của Ethereum) và `0x06` (SHA3-256 của NIST), đồng thời soi trực tiếp ranh giới `135` so với `136` byte (nơi `0x01` và `0x80` gộp thành `0x81` trên cùng một byte cuối).

```rust
const RC: [u64; 24] = [
    0x0000000000000001, 0x0000000000008082, 0x800000000000808a, 0x8000000080008000,
    0x000000000000808b, 0x0000000080000001, 0x8000000080008081, 0x8000000000008009,
    0x000000000000008a, 0x0000000000000088, 0x0000000080008009, 0x000000008000000a,
    0x000000008000808b, 0x800000000000008b, 0x8000000000008089, 0x8000000000008003,
    0x8000000000008002, 0x8000000000000080, 0x000000000000800a, 0x800000008000000a,
    0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
];
const ROTC: [u32; 24] = [
    1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44,
];
const PIL: [usize; 24] = [
    10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1,
];

fn keccak_f(a: &mut [u64; 25]) {
    let mut bc = [0u64; 5];
    for &rc in &RC {
        for x in 0..5 { bc[x] = a[x] ^ a[x + 5] ^ a[x + 10] ^ a[x + 15] ^ a[x + 20]; }
        for x in 0..5 {
            let t = bc[(x + 4) % 5] ^ bc[(x + 1) % 5].rotate_left(1);
            for y in (0..25).step_by(5) { a[y + x] ^= t; }
        }
        let mut t = a[1];
        for i in 0..24 {
            let j = PIL[i];
            let tmp = a[j];
            a[j] = t.rotate_left(ROTC[i]);
            t = tmp;
        }
        for y in (0..25).step_by(5) {
            bc.copy_from_slice(&a[y..y + 5]);
            for x in 0..5 { a[y + x] ^= (!bc[(x + 1) % 5]) & bc[(x + 2) % 5]; }
        }
        a[0] ^= rc;
    }
}

fn pad_keccak(data: &[u8], domain_byte: u8) -> Vec<u8> {
    const RATE: usize = 136; // 1088 bit = 136 byte
    let mut padded = Vec::with_capacity(data.len() + RATE);
    padded.extend_from_slice(data);
    padded.push(domain_byte);
    while !padded.len().is_multiple_of(RATE) { padded.push(0x00); }
    let n = padded.len();
    padded[n - 1] |= 0x80;
    padded
}

fn sponge_256(data: &[u8], domain_byte: u8) -> [u8; 32] {
    let mut a = [0u64; 25];
    for block in pad_keccak(data, domain_byte).chunks(136) {
        for (i, word) in block.chunks(8).enumerate() {
            a[i] ^= u64::from_le_bytes(word.try_into().unwrap());
        }
        keccak_f(&mut a);
    }
    let mut out = [0u8; 32];
    for (chunk, lane) in out.chunks_mut(8).zip(&a) { chunk.copy_from_slice(&lane.to_le_bytes()); }
    out
}

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{:02x}", x)).collect() }

fn main() {
    let kec_empty = sponge_256(b"", 0x01);  // Keccak-256 (Ethereum)
    let sha3_empty = sponge_256(b"", 0x06); // SHA3-256 (NIST FIPS 202)
    assert_eq!(hex(&kec_empty), "c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470");
    assert_eq!(hex(&sha3_empty), "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a");
    assert_ne!(kec_empty, sha3_empty);

    // Biên khối 135 vs 136 byte
    let p135 = pad_keccak(&vec![b'a'; 135], 0x01);
    let p136 = pad_keccak(&vec![b'a'; 136], 0x01);
    assert_eq!(p135.len(), 136);
    assert_eq!(p135[135], 0x81, "0x01 | 0x80 gộp chung trên 1 byte cuối!");
    assert_eq!(p136.len(), 272);
    assert_eq!(p136[136], 0x01);
    assert_eq!(p136[271], 0x80);

    let flip: u32 = sponge_256(&[0, 0], 0x01).iter().zip(&sponge_256(&[0, 1], 0x01))
        .map(|(x, y)| (x ^ y).count_ones()).sum();
    assert!((96..=160).contains(&flip));
    println!("Thí nghiệm 1 OK: Keccak(0x01) != SHA3(0x06), p135=136B (0x81), p136=272B, đổi {flip}/256 bit!");
}
```

### Thí nghiệm 2: Chữ ký Hàm 4-Byte (`selector`), Chủ đề Sự kiện & Tìm Va chạm Sinh nhật

Thí nghiệm thứ hai dùng Keccak-256 thật để xác minh các bộ chọn ERC-20 chuẩn trên Etherscan (`0xa9059cbb`, `0x70a08231`), chứng minh chỉ một dấu cách thừa làm thay đổi hoàn toàn selector, và chạy một cuộc săn va chạm tiền tố 16-bit theo nghịch lý ngày sinh (*Birthday Paradox*) cho thấy chỉ mất khoảng vài trăm hàm là hai chữ ký hợp lệ khác nhau đã đụng độ cùng chữ ký rút gọn.

```rust
use std::collections::HashMap;

const RC: [u64; 24] = [
    1, 0x8082, 0x800000000000808a, 0x8000000080008000, 0x808b, 0x80000001,
    0x8000000080008081, 0x8000000000008009, 0x8a, 0x88, 0x80008009, 0x8000000a,
    0x8000808b, 0x800000000000008b, 0x8000000000008089, 0x8000000000008003,
    0x8000000000008002, 0x8000000000000080, 0x800a, 0x800000008000000a,
    0x8000000080008081, 0x8000000000008080, 0x80000001, 0x8000000080008008,
];
const ROTC: [u32; 24] = [1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44];
const PIL: [usize; 24] = [10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1];

fn keccak256(data: &[u8]) -> [u8; 32] {
    let (mut a, mut bc, mut p) = ([0u64; 25], [0u64; 5], data.to_vec());
    p.push(0x01);
    while !p.len().is_multiple_of(136) { p.push(0); }
    let n = p.len();
    p[n - 1] |= 0x80;
    for blk in p.chunks(136) {
        for (i, w) in blk.chunks(8).enumerate() { a[i] ^= u64::from_le_bytes(w.try_into().unwrap()); }
        for &rc in &RC {
            for x in 0..5 { bc[x] = a[x] ^ a[x + 5] ^ a[x + 10] ^ a[x + 15] ^ a[x + 20]; }
            for x in 0..5 {
                let t = bc[(x + 4) % 5] ^ bc[(x + 1) % 5].rotate_left(1);
                for y in (0..25).step_by(5) { a[y + x] ^= t; }
            }
            let mut t = a[1];
            for i in 0..24 { let j = PIL[i]; let tmp = a[j]; a[j] = t.rotate_left(ROTC[i]); t = tmp; }
            for y in (0..25).step_by(5) {
                bc.copy_from_slice(&a[y..y + 5]);
                for x in 0..5 { a[y + x] ^= (!bc[(x + 1) % 5]) & bc[(x + 2) % 5]; }
            }
            a[0] ^= rc;
        }
    }
    let mut out = [0u8; 32];
    for (c, l) in out.chunks_mut(8).zip(&a) { c.copy_from_slice(&l.to_le_bytes()); }
    out
}

fn selector(sig: &str) -> [u8; 4] { keccak256(sig.as_bytes())[..4].try_into().unwrap() }

fn main() {
    assert_eq!(selector("transfer(address,uint256)"), [0xa9, 0x05, 0x9c, 0xbb]);
    assert_eq!(selector("balanceOf(address)"), [0x70, 0xa0, 0x82, 0x31]);
    assert_ne!(selector("transfer(address,uint256)"), selector("transfer(address, uint256)"));

    let mut seen: HashMap<[u8; 2], String> = HashMap::new();
    let mut hit = None;
    for i in 0..5_000u32 {
        let sig = format!("withdraw_{i}(uint256)");
        let sel = selector(&sig);
        if let Some(prev) = seen.insert([sel[0], sel[1]], sig.clone()) {
            hit = Some((prev, sig, [sel[0], sel[1]]));
            break;
        }
    }
    let (s1, s2, p) = hit.expect("va chạm tiền tố 16-bit phải xuất hiện sớm");
    println!("Thí nghiệm 2 OK: `{s1}` và `{s2}` trùng 2 byte đầu {:02x}{:02x} chỉ sau {} lần thử!", p[0], p[1], seen.len());
}
```

### Thí nghiệm 3: Mã hóa Solidity ABI Head–Tail, Bù hai Âm & Chặn Đệm Bẩn

Thí nghiệm thứ ba minh họa ba cơ chế tinh tế nhất của Solidity ABI: (1) mở rộng dấu `0xFF` cho số nguyên âm `AbiVal::Int(-1)` và `Int(-2)`, (2) xếp con trỏ `offset = 96` cùng độ dài UTF-8 `9` byte cho chuỗi tiếng Việt `"xin chào"` (`8` ký tự nhưng `9` byte), và (3) từ chối dứt khoát địa chỉ có rác ở `12` byte đệm đầu hoặc số `uint256` vượt quá ngưỡng `u128::MAX`.

```rust
#[derive(Clone, PartialEq)]
enum AbiVal {
    Uint(u128),
    Int(i128),
    Bool(bool),
    Address([u8; 20]),
    Text(String),
}

impl AbiVal {
    fn is_dynamic(&self) -> bool { matches!(self, AbiVal::Text(_)) }
    fn word(v: u128) -> [u8; 32] {
        let mut w = [0u8; 32];
        w[16..].copy_from_slice(&v.to_be_bytes());
        w
    }
    fn head_word(&self) -> [u8; 32] {
        match self {
            AbiVal::Uint(v) => Self::word(*v),
            AbiVal::Bool(b) => Self::word(*b as u128),
            AbiVal::Int(v) => {
                let mut o = if *v < 0 { [0xFFu8; 32] } else { [0u8; 32] };
                o[16..].copy_from_slice(&(*v as u128).to_be_bytes());
                o
            }
            AbiVal::Address(a) => {
                let mut o = [0u8; 32];
                o[12..].copy_from_slice(a);
                o
            }
            AbiVal::Text(_) => [0u8; 32],
        }
    }
    fn tail(&self) -> Vec<u8> {
        let AbiVal::Text(s) = self else { return Vec::new(); };
        let b = s.as_bytes();
        let mut v = Self::word(b.len() as u128).to_vec();
        v.extend_from_slice(b);
        while !v.len().is_multiple_of(32) { v.push(0); }
        v
    }
}

fn abi_encode(vals: &[AbiVal]) -> Vec<u8> {
    let head_size = vals.len() * 32;
    let (mut head, mut tail) = (Vec::with_capacity(head_size), Vec::new());
    for v in vals {
        if v.is_dynamic() {
            head.extend_from_slice(&AbiVal::word((head_size + tail.len()) as u128));
            tail.extend_from_slice(&v.tail());
        } else {
            head.extend_from_slice(&v.head_word());
        }
    }
    head.extend_from_slice(&tail);
    head
}

fn read_uint(data: &[u8], slot: usize) -> Option<u128> {
    let d = data.get(slot * 32..slot * 32 + 32)?;
    if d[..16].iter().any(|&b| b != 0) { return None; }
    Some(u128::from_be_bytes(d[16..].try_into().ok()?))
}

fn read_address(data: &[u8], slot: usize) -> Option<[u8; 20]> {
    let d = data.get(slot * 32..slot * 32 + 32)?;
    if d[..12].iter().any(|&b| b != 0) { return None; }
    d[12..].try_into().ok()
}

fn main() {
    let neg = abi_encode(&[AbiVal::Int(-1), AbiVal::Int(-2)]);
    assert!(neg[..32].iter().all(|&b| b == 0xFF));
    assert_eq!(neg[63], 0xFE);

    let enc = abi_encode(&[AbiVal::Uint(42), AbiVal::Text("xin chào".into()), AbiVal::Bool(true)]);
    assert_eq!(enc.len(), 160);
    assert_eq!(read_uint(&enc, 1), Some(96)); // con trỏ = 3 × 32 byte
    assert_eq!(read_uint(&enc, 3), Some(9));  // "xin chào": 8 ký tự nhưng 9 byte UTF-8!

    let addr = [0x74u8; 20];
    let mut dirty_addr = abi_encode(&[AbiVal::Address(addr)]);
    assert_eq!(read_address(&dirty_addr, 0), Some(addr));
    dirty_addr[0] = 0xAA;
    assert_eq!(read_address(&dirty_addr, 0), None);

    let mut huge_uint = [0u8; 32];
    huge_uint[0] = 1;
    assert_eq!(read_uint(&huge_uint, 0), None);
    println!("Thí nghiệm 3 OK: bù hai 0xFF, offset=96, UTF-8=9 byte, chặn đệm bẩn & tràn u128!");
}
```

### Thí nghiệm 4: Tuần tự hóa RLP Song ánh, Biên `55/56` Byte & Kiểm tra Dạng Tối giản

Thí nghiệm thứ tư triển khai đầy đủ bộ mã hóa `Rlp`, đối chiếu trực tiếp các vector trong *Ethereum Yellow Paper* (`"dog"`, `0` thành `0x80`, `15` thành `0x0f`, `1024` thành `0x820400`, `["cat", "dog"]` thành `c88363617483646f67`), chứng minh ranh giới chuyển từ định dạng ngắn sang dạng dài tại `55` vs `56` byte, và viết hàm `is_canonical_rlp_uint` phát hiện các mã hóa không tối giản gây lỗi giao dịch khả biến.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
enum Rlp {
    Bytes(Vec<u8>),
    List(Vec<Rlp>),
}

impl Rlp {
    fn encode(&self) -> Vec<u8> {
        match self {
            Rlp::Bytes(b) if b.len() == 1 && b[0] < 0x80 => b.clone(),
            Rlp::Bytes(b) => {
                let mut v = Self::prefix(b.len(), 0x80);
                v.extend_from_slice(b);
                v
            }
            Rlp::List(items) => {
                let mut payload = Vec::new();
                for x in items {
                    payload.extend_from_slice(&x.encode());
                }
                let mut v = Self::prefix(payload.len(), 0xC0);
                v.extend_from_slice(&payload);
                v
            }
        }
    }

    fn prefix(len: usize, base: u8) -> Vec<u8> {
        if len < 56 {
            vec![base + len as u8]
        } else {
            let b = len.to_be_bytes();
            let skip = b.iter().position(|&x| x != 0).unwrap();
            let mut v = vec![base + 55 + (b.len() - skip) as u8];
            v.extend_from_slice(&b[skip..]);
            v
        }
    }

    fn uint(v: u128) -> Self {
        if v == 0 { return Rlp::Bytes(vec![]); }
        let b = v.to_be_bytes();
        let skip = b.iter().position(|&x| x != 0).unwrap();
        Rlp::Bytes(b[skip..].to_vec())
    }
}

fn is_canonical_rlp_uint(encoded: &[u8]) -> bool {
    match encoded {
        [0x80] => true,                         // 0 phải là chuỗi rỗng 0x80
        [0x00] => false,                        // 0x00 là phi chuẩn cho số 0!
        [b] if *b < 0x80 => true,               // 1..=127 tự mã hóa
        [0x81, b] if *b >= 0x80 => true,        // 128..=255 cần 0x81
        [tag, first, ..] if *tag > 0x81 && *tag < 0xB8 => *first != 0,
        _ => false,
    }
}

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{:02x}", x)).collect() }

fn main() {
    assert_eq!(hex(&Rlp::Bytes(b"dog".to_vec()).encode()), "83646f67");
    assert_eq!(hex(&Rlp::uint(0).encode()), "80");
    assert_eq!(hex(&Rlp::uint(15).encode()), "0f");
    assert_eq!(hex(&Rlp::uint(1024).encode()), "820400");
    assert_eq!(
        hex(&Rlp::List(vec![Rlp::Bytes(b"cat".into()), Rlp::Bytes(b"dog".into())]).encode()),
        "c88363617483646f67"
    );
    assert_eq!(Rlp::Bytes(vec![b'a'; 55]).encode()[0], 0x80 + 55);
    assert_eq!(Rlp::Bytes(vec![b'a'; 56]).encode()[0], 0xB7 + 1);

    assert!(is_canonical_rlp_uint(&[0x80]));
    assert!(!is_canonical_rlp_uint(&[0x00]));
    assert!(!is_canonical_rlp_uint(&[0x81, 0x0f]));
    println!("Thí nghiệm 4 OK: vector Yellow Paper, biên 55/56 byte & phát hiện RLP không tối giản!");
}
```

### Thí nghiệm 5: Giao dịch EIP-1559 (`0x02 || rlp`), Trần Phí & Leo thang Base Fee `8` Khối

Thí nghiệm cuối cùng ghép lớp RLP với mô hình kinh tế EIP-1559: đóng gói tải trọng ký `0x02 || rlp([...])`, tính chi phí khóa tối đa an toàn bằng `checked_mul`/`checked_add`, kiểm chứng bốn mức `base_fee` (`10`, `50`, `99`, `120` gwei) với hành vi bóp tiền bo và trả `None` khi vượt trần, đồng thời mô phỏng sự leo thang hàm mũ `+12,5%/khối` sau `8` khối đầy liên tiếp (`30 gwei` $\to$ `76 gwei`).

```rust
type Address = [u8; 20];

struct Tx1559 {
    chain_id: u64,
    nonce: u64,
    max_priority_fee: u128,
    max_fee: u128,
    gas_limit: u64,
    to: Option<Address>,
    value: u128,
    data: Vec<u8>,
}

impl Tx1559 {
    fn rlp_uint(v: u128) -> Vec<u8> {
        if v == 0 { return vec![0x80]; }
        let b = v.to_be_bytes();
        let skip = b.iter().position(|&x| x != 0).unwrap();
        let slice = &b[skip..];
        if slice.len() == 1 && slice[0] < 0x80 {
            slice.to_vec()
        } else {
            let mut out = vec![0x80 + slice.len() as u8];
            out.extend_from_slice(slice);
            out
        }
    }

    fn rlp_bytes(b: &[u8]) -> Vec<u8> {
        if b.len() == 1 && b[0] < 0x80 {
            b.to_vec()
        } else if b.len() < 56 {
            let mut out = vec![0x80 + b.len() as u8];
            out.extend_from_slice(b);
            out
        } else {
            let len_b = b.len().to_be_bytes();
            let skip = len_b.iter().position(|&x| x != 0).unwrap();
            let mut out = vec![0xB7 + (len_b.len() - skip) as u8];
            out.extend_from_slice(&len_b[skip..]);
            out.extend_from_slice(b);
            out
        }
    }

    fn signing_payload(&self) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(&Self::rlp_uint(self.chain_id as u128));
        body.extend_from_slice(&Self::rlp_uint(self.nonce as u128));
        body.extend_from_slice(&Self::rlp_uint(self.max_priority_fee));
        body.extend_from_slice(&Self::rlp_uint(self.max_fee));
        body.extend_from_slice(&Self::rlp_uint(self.gas_limit as u128));
        match self.to {
            Some(a) => body.extend_from_slice(&Self::rlp_bytes(&a)),
            None => body.push(0x80),
        }
        body.extend_from_slice(&Self::rlp_uint(self.value));
        body.extend_from_slice(&Self::rlp_bytes(&self.data));
        body.push(0xC0); // access_list rỗng
        let mut out = vec![0x02];
        if body.len() < 56 {
            out.push(0xC0 + body.len() as u8);
        } else {
            let lb = body.len().to_be_bytes();
            let skip = lb.iter().position(|&x| x != 0).unwrap();
            out.push(0xF7 + (lb.len() - skip) as u8);
            out.extend_from_slice(&lb[skip..]);
        }
        out.extend_from_slice(&body);
        out
    }

    fn max_cost(&self) -> Option<u128> {
        self.max_fee.checked_mul(self.gas_limit as u128)?.checked_add(self.value)
    }

    fn effective_gas_price(&self, base_fee: u128) -> Option<u128> {
        let headroom = self.max_fee.checked_sub(base_fee)?;
        Some(base_fee + self.max_priority_fee.min(headroom))
    }
}

fn main() {
    let tx = Tx1559 {
        chain_id: 1,
        nonce: 42,
        max_priority_fee: 2_000_000_000,
        max_fee: 100_000_000_000,
        gas_limit: 65_000,
        to: Some([0xA0; 20]),
        value: 0,
        data: vec![0xa9, 0x05, 0x9c, 0xbb],
    };
    let payload = tx.signing_payload();
    assert_eq!(payload[0], 0x02);
    assert_eq!(tx.max_cost(), Some(6_500_000_000_000_000));
    assert_eq!(tx.effective_gas_price(10_000_000_000), Some(12_000_000_000));
    assert_eq!(tx.effective_gas_price(99_000_000_000), Some(100_000_000_000));
    assert_eq!(tx.effective_gas_price(100_000_000_001), None);

    let mut base = 30_000_000_000u128; // 30 gwei
    for _ in 0..8 { base += base / 8; }
    println!("Thí nghiệm 5 OK: payload={} byte, 30 gwei sau 8 khối đầy = {} gwei", payload.len(), base / 1_000_000_000);
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch73/src/main.rs](./code/ch73/src/main.rs))**: Triển khai đầy đủ cả sáu phần (`Keccak-256`, `selector` / `event_topic`, `AbiValue` / `abi_encode` / `build_calldata` / `read_uint` / `read_address`, `Rlp`, `Tx1559`, và `Erc20`) bằng **Rust 2024 thuần `std`**, `0` phụ thuộc ngoài, và **`31` bài kiểm thử đơn vị tất định** bao phủ toàn bộ vector Keccak, biên `136` byte, tuyết lở, chữ ký ERC-20, bù hai âm, UTF-8 đa byte, RLP Yellow Paper và bất biến EIP-1559. Chạy trực tiếp từ thư mục `code/` bằng `cargo run -p ch73` và `cargo test -p ch73` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `code/ch73/src/main.rs` & Bất biến Kỹ thuật

Toàn bộ crate `ch73` được tổ chức theo `6` phần phân tầng rõ ràng từ tầng hàm băm xuống tầng giao dịch và ràng buộc kiểu:

1. **Phần 1 — Keccak-256 (`RC`, `ROTC`, `PIL`, `keccak_f`, `keccak256`, `hex`)**:
   - Dùng trạng thái mảng phẳng `[u64; 25]` (`index = x + 5*y`) đặt trực tiếp trên Stack, tốc độ hút `RATE = 136` byte (`1088` bit), byte tách miền `0x01` (chuẩn Keccak gốc) và nạp/xuất theo chuẩn little-endian.
2. **Phần 2 — Chữ ký Hàm & Chủ đề Sự kiện (`selector`, `event_topic`)**:
   - `selector` cắt đúng `4` byte đầu `[b[0], b[1], b[2], b[3]]` của `keccak256`; `event_topic` giữ nguyên `32` byte đầy đủ cho `topic0`.
3. **Phần 3 — Bộ máy ABI (`Address`, `AbiValue`, `abi_encode`, `build_calldata`, `read_uint`, `read_address`)**:
   - Tách rạch ròi kiểu tĩnh (`head_word`) và kiểu động (`is_dynamic` + `tail`); `Int(i128)` mở rộng dấu `0xFF` trên `16` byte cao; `abi_encode` tính `offset = head_size + tail.len()` từ đầu vùng tham số; `read_uint` và `read_address` từ chối tràn `u128` hoặc đệm bẩn bằng `Option`.
4. **Phần 4 — Tuần tự hóa RLP (`Rlp`, `Rlp::encode`, `Rlp::prefix`, `Rlp::uint`)**:
   - Bảo đảm tính song ánh tuyệt đối: byte `< 0x80` tự mã hóa, ngưỡng ngắn/dài đặt ở `55`/`56` byte (`0x80`/`0xB7` cho `Bytes`, `0xC0`/`0xF7` cho `List`), và `Rlp::uint(0)` trả về `Rlp::Bytes(vec![])` $\to$ `0x80`.
5. **Phần 5 — Giao dịch EIP-1559 (`Tx1559`)**:
   - Đóng gói `signing_payload` bắt đầu bằng `0x02`, dùng `Rlp::List(vec![])` cho `access_list`, `Rlp::Bytes(vec![])` cho `to: None`, và tính `effective_gas_price` qua `checked_sub` để bảo toàn bất biến `price <= max_fee`.
6. **Phần 6 — Ràng buộc Kiểu Giống `alloy::sol!` (`Erc20`, `address_from_hex`)**:
   - Khóa chặt chữ ký ERC-20 bằng các hằng số `&'static str` (`TRANSFER_SIG`, `BALANCE_OF_SIG`, `APPROVE_SIG`, `TRANSFER_EVENT`) và cung cấp các phương thức có kiểu tham số tĩnh trả về `calldata` sẵn sàng gửi vào `Tx1559::data`.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (Compiler Error Guide)

Khi lập trình ngăn xếp mật mã và tuần tự hóa byte Ethereum bằng Rust 2024, bạn sẽ thường xuyên gặp năm lỗi biên dịch `rustc` tiêu biểu cùng ba bẫy logic im lặng dưới đây:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Triệu chứng | Nguyên nhân trong mã nguồn Ethereum Rust | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0308** | ``expected `[u8; 4]`, found `Vec<u8>` `` | Hàm trả về `selector` (`[u8; 4]`) hoặc `Address` (`[u8; 20]`) nhưng lại trả về một lát cắt `.to_vec()` (`Vec<u8>`) hoặc truyền nhầm kích thước mảng. | Chuyển đổi an toàn bằng `.try_into().unwrap()` khi độ dài lát cắt đã biết chính xác lúc biên dịch (như `sig_hash[..4]`). |
| **E0277** | ``the trait bound `AbiItem: Eq` / `Hash` is not satisfied`` | Đưa kiểu enum/struct đại diện cho tham số ABI hoặc khóa bộ nhớ đệm chữ ký vào `HashSet` / `HashMap` nhưng quên dẫn xuất `Eq` và `Hash`. | Bổ sung `#[derive(PartialEq, Eq, Hash)]` (lưu ý `PartialEq` phải đi kèm `Eq` đầy đủ). |
| **E0502** | `cannot borrow pool.pending as mutable because it is also borrowed as immutable` | Giữ tham chiếu `&Tx1559` lấy từ `pool.pending.get(&nonce)` xuyên qua lời gọi `pool.pending.insert(nonce, new_tx)` khi thay thế giao dịch kẹt nonce. | Rút các giá trị số nguyên `Copy` (`let old_fee = old.max_fee;`) hoặc kết thúc hẳn nhánh dùng `old` trước khi gọi `insert(...)`. |
| **E0382** | `use of moved value: dest` | Bọc `[u8; 20]` thành struct `Address` mới nhưng quên dẫn xuất `Copy`, khiến truyền `dest` cho một hàm là mất quyền dùng tiếp cho giao dịch sau. | Dẫn xuất `#[derive(Clone, Copy)]` cho các kiểu định danh kích thước cố định nhỏ (`Address`, `Selector`, `B256`) hoặc truyền theo tham chiếu `&`. |
| **E0596** | `cannot borrow rlp_buf as mutable, as it is not declared as mutable` | Khởi tạo đệm `Vec<u8>` không có `mut` rồi gọi `.push(...)` hoặc `.extend_from_slice(...)` khi lắp ghép tải trọng RLP / ABI. | Khai báo `let mut rlp_buf = ...` tại nơi khởi tạo bộ đệm lắp ghép byte. |
| **Bẫy Logic (Không lỗi biên dịch)** | Selector sai `a9059cbb`, `offset` ABI lệch `4` byte, hoặc `RLP(0)` ra `0x00` | Dùng `0x06` (SHA-3) thay `0x01`, chèn dấu cách sau dấu phẩy trong chữ ký, cộng `4` byte selector vào `offset`, hoặc quên nhánh `v == 0` của RLP. | Đối chiếu với vector công khai Etherscan & Yellow Paper; kiểm thử ranh giới `135/136` byte và `55/56` byte RLP. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa lỗi dưới đây tái hiện hai lỗi phổ biến ở tầng kiểu mảng byte cố định (`E0308`) và thiếu trait khóa băm cho `HashSet` (`E0277`) khi làm việc với chữ ký hàm và phần tử ABI:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
#[derive(Debug)]
struct Address([u8; 20]);

#[derive(Debug)]
enum AbiItem {
    Addr(Address),
}

fn check_selector(sig_hash: [u8; 32]) -> [u8; 4] {
    let v: Vec<u8> = sig_hash[..4].to_vec();
    v
}

fn main() {
    let item = AbiItem::Addr(Address([0x22; 20]));
    let mut cache = std::collections::HashSet::new();
    cache.insert(item);
    let _ = check_selector([0u8; 32]);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ trình biên dịch `rustc --edition 2024`:

```text
error[E0308]: mismatched types
  --> /tmp/diag_ch73_a.rs:11:5
   |
 9 | fn check_selector(sig_hash: [u8; 32]) -> [u8; 4] {
   |                                          ------- expected `[u8; 4]` because of return type
10 |     let v: Vec<u8> = sig_hash[..4].to_vec();
11 |     v
   |     ^ expected `[u8; 4]`, found `Vec<u8>`
   |
   = note: expected array `[u8; 4]`
             found struct `Vec<u8>`

error[E0277]: the trait bound `AbiItem: Eq` is not satisfied
    --> /tmp/diag_ch73_a.rs:17:11
     |
  17 |     cache.insert(item);
     |           ^^^^^^ ---- `AbiItem` doesn't satisfy the trait bound
     |           |
     |           unsatisfied trait bound
     |
help: the trait `Eq` is not implemented for `AbiItem`
    --> /tmp/diag_ch73_a.rs:5:1
     |
   5 | enum AbiItem {
     | ^^^^^^^^^^^^

error[E0277]: the trait bound `AbiItem: Hash` is not satisfied
    --> /tmp/diag_ch73_a.rs:17:11
     |
  17 |     cache.insert(item);
     |           ^^^^^^ ---- `AbiItem` doesn't satisfy the trait bound
     |           |
     |           unsatisfied trait bound
```

Tương tự, khi xử lý thay thế giao dịch trên `BTreeMap` theo nonce (`E0502`), tái sử dụng một `NonCopyAddress` thiếu `Copy` (`E0382`), hoặc quên `mut` trên bộ đệm RLP (`E0596`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (nhóm lỗi Borrow Checker, Move & Mutability):
use std::collections::BTreeMap;

#[derive(Debug)]
struct NonCopyAddress([u8; 20]);

struct PendingPool {
    pending: BTreeMap<u64, Vec<u8>>,
}

fn send_to(to: NonCopyAddress) {
    let _ = to;
}

fn bump_or_insert(pool: &mut PendingPool, nonce: u64, new_tx: Vec<u8>) {
    let old = pool.pending.get(&nonce).unwrap();
    pool.pending.insert(nonce, new_tx);
    println!("replaced {} bytes", old.len());
}

fn main() {
    let dest = NonCopyAddress([0x74; 20]);
    send_to(dest);
    send_to(dest);

    let rlp_buf = vec![0x80u8];
    rlp_buf.push(0x01);

    let mut pool = PendingPool { pending: BTreeMap::new() };
    bump_or_insert(&mut pool, 5, vec![0x02]);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ trình biên dịch `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `pool.pending` as mutable because it is also borrowed as immutable
  --> /tmp/diag_ch73_b.rs:16:5
   |
15 |     let old = pool.pending.get(&nonce).unwrap();
   |               ------------ immutable borrow occurs here
16 |     pool.pending.insert(nonce, new_tx);
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
17 |     println!("replaced {} bytes", old.len());
   |                                   --- immutable borrow later used here

error[E0382]: use of moved value: `dest`
  --> /tmp/diag_ch73_b.rs:23:13
   |
21 |     let dest = NonCopyAddress([0x74; 20]);
   |         ---- move occurs because `dest` has type `NonCopyAddress`, which does not implement the `Copy` trait
22 |     send_to(dest);
   |             ---- value moved here
23 |     send_to(dest);
   |             ^^^^ value used here after move
   |
note: consider changing this parameter type in function `send_to` to borrow instead if owning the value isn't necessary

error[E0596]: cannot borrow `rlp_buf` as mutable, as it is not declared as mutable
  --> /tmp/diag_ch73_b.rs:26:5
   |
26 |     rlp_buf.push(0x01);
   |     ^^^^^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
25 |     let mut rlp_buf = vec![0x80u8];
   |         +++
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Keccak-256 (`0x01`) khác NIST SHA3-256 (`0x06`) đúng một byte tách miền nhưng đổi toàn bộ kết quả**: Cấu trúc bọt biển `1600` bit (`136` byte Rate + `64` byte Capacity ẩn) chống tự nhiên tấn công mở rộng độ dài; mọi cài đặt đều phải đối chiếu bằng vector công khai bên ngoài (`keccak256("")`, selector ERC-20) và kiểm tra ranh giới `135/136` byte.
2. **Chữ ký hàm `4` byte có xác suất va chạm thực tế (`2³²`), còn `topic0` `32` byte thì không**: Không bao giờ dùng 4-byte selector làm ranh giới phân quyền bảo mật hoặc tin tưởng tên hàm giải mã mù nếu chưa đối chiếu chữ ký đầy đủ.
3. **Solidity ABI đóng gói mọi phần tử thành bội số `32` byte theo mô hình Đầu–Đuôi**: Số âm dùng bù hai mở rộng dấu `0xFF`; dữ liệu động đặt `offset` ở Đầu tính từ đầu vùng tham số (sau `4` byte selector), độ dài chuỗi tính theo byte UTF-8; và hàm giải mã phải từ chối tràn `u128` lẫn đệm bẩn.
4. **RLP đòi hỏi mã hóa song ánh tối giản tuyệt đối để giữ duy nhất mã băm giao dịch và nút Merkle Patricia Trie**: Số nguyên không được chứa byte `0` thừa ở đầu, số `0` biến thành chuỗi rỗng `0x80` (không phải `0x00`), và byte đơn `< 0x80` đi thẳng không cần tiền tố.
5. **EIP-1559 biến đấu giá gas mù thành giá cơ sở đốt + tiền bo bị chặn bởi trần `max_fee`**: Khi `base_fee > max_fee`, giao dịch không hợp lệ trong khối đó (`None`); hiểu đúng cơ chế `signing_payload` (`0x02 || rlp`) và cách `alloy::sol!` tự động hóa ràng buộc kiểu là nền tảng trực tiếp để xây dựng ví, bộ lập chỉ mục và bot MEV ([Chương 78](./chuong_78.md)).

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Địa chỉ Checksum EIP-55 `checksum_eip55` & `verify_eip55`)**:
   Một địa chỉ Ethereum viết thường toàn bộ (`0x5aaeb6...`) rất dễ gõ nhầm một ký tự mà không hay biết. Chuẩn **EIP-55** giấu trung bình `15` bit kiểm lỗi ngay vào cách viết hoa/thường các chữ cái hex `a–f` mà không làm tăng độ dài `42` ký tự của địa chỉ:
   - Sử dụng `keccak256` và `address_from_hex` của crate `ch73`: viết `pub fn checksum_eip55(address: &[u8; 20]) -> String` chuyển `20` byte thành chuỗi hex thường `40` ký tự (không `0x`), băm chuỗi ASCII thường đó bằng `keccak256`, rồi duyệt từng ký tự hex thứ `i`: nếu là chữ cái `a..=f` và nibble thứ `i` của băm (`>= 8`) thì viết hoa.
   - Viết `pub fn verify_eip55(address: &str) -> bool` từ chối chuỗi sai độ dài hoặc chứa ký tự không phải hex, chấp nhận địa chỉ toàn thường hoặc toàn hoa (tương thích ngược dạng cũ không có checksum), và kiểm khớp `checksum_eip55` nếu địa chỉ có trộn hoa/thường. Viết `#[test]` và `fn main()` đối chiếu đủ `4` vector chuẩn trong văn bản EIP-55.

2. **Bài tập 2 (Trung bình — Hàng đợi Thay thế Giao dịch EIP-1559 `PendingPool`)**:
   Khi `base_fee` mạng tăng nhanh làm giao dịch ở `nonce` nhỏ nhất bị treo, bot phải gửi giao dịch thay thế (*replacement transaction*) có cùng `nonce` để đẩy nhanh xác nhận hoặc hủy giao dịch. Tuy nhiên, các nút Geth/Reth chỉ cho phép thay thế khi **cả hai** trường `max_fee` và `max_priority_fee` cùng tăng ít nhất `bump_percent` (mặc định `10%`):
   - Xây dựng `pub struct PendingPool { pub pending: BTreeMap<u64, Tx1559>, pub bump_percent: u128 }` và `pub enum InsertOutcome { Added, Replaced { old_max_fee: u128 }, RejectedUnderpriced }`.
   - Cài đặt `pub fn insert(&mut self, tx: Tx1559) -> InsertOutcome` kiểm tra ngưỡng tăng tối thiểu bằng số học chia làm tròn lên không tràn (`div_ceil(100)`) trên **cả** `max_fee` lẫn `max_priority_fee`; chỉ tăng một trong hai phải trả `RejectedUnderpriced`.
   - Cài đặt `pub fn blocking_nonce(&self) -> Option<u64>` trả về `nonce` nhỏ nhất đang kẹt hàng đợi, kèm `#[test]` và `fn main()` kiểm chứng.

3. **Bài tập 3 (Nâng cao — Bộ giải mã RLP Nghiêm ngặt Chống Malleability & Định địa chỉ `CREATE` / `CREATE2`)**:
   Trong `code/ch73/src/main.rs`, ta đã có bộ mã hóa `Rlp::encode`. Nhưng một nút Ethereum hay bộ phân tích giao dịch thực thụ còn phải **giải mã RLP nghiêm ngặt** — nghĩa là không chỉ đọc đúng chuỗi byte hợp lệ, mà còn phải **chủ động từ chối mọi mã hóa phi chuẩn** để chặn tấn công giao dịch khả biến (*transaction malleability*):
   - Định nghĩa `pub enum RlpError { EmptyInput, UnexpectedEof, TrailingBytes, NonCanonicalSingleByte, NonCanonicalLength, LeadingZeroInLength, NonMinimalUint, IntegerOverflow }`.
   - Cài đặt `pub fn decode_rlp_prefix(input: &[u8]) -> Result<(Rlp, usize), RlpError>` và `pub fn decode_rlp_exact(input: &[u8]) -> Result<Rlp, RlpError>` cùng `pub fn decode_rlp_uint(item: &Rlp) -> Result<u128, RlpError>`, từ chối triệt để `[0x81, 0x05]` (`NonCanonicalSingleByte`), độ dài `< 56` viết bằng dạng dài `[0xB8, 0x02, ...]` (`NonCanonicalLength`), byte `0` đầu ở trường độ dài dài (`LeadingZeroInLength`), số nguyên RLP chứa byte `0x00` đầu (`NonMinimalUint`, bao gồm `[0x00]` cho số `0`), và dữ liệu dư đuôi (`TrailingBytes`).
   - Kết hợp `Rlp` và `keccak256` của crate `ch73` để cài đặt `pub fn create_address(sender: Address, nonce: u64) -> Address` và `pub fn create2_address(sender: Address, salt: [u8; 32], init_code_hash: [u8; 32]) -> Address`. Viết `#[test]` và `fn main()` kiểm chứng khứ hồi giải mã `Tx1559`, từ chối toàn bộ ca RLP phi chuẩn, và khớp các vector địa chỉ thật của Ethereum (`CREATE` ở `nonce = 0, 1` và vector chuẩn EIP-1014 `CREATE2`).

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy chuyển `20` byte thành chuỗi ASCII `40` ký tự viết thường bằng `format!("{:02x}", b)` rồi băm chính chuỗi `40` byte ASCII đó (`keccak256(lower.as_bytes())`), tuyệt đối không băm `20` byte nhị phân thô! Với ký tự ở chỉ số `i`, nibble thứ `i` nằm ở nửa byte cao (`hash[i / 2] >> 4`) khi `i` chẵn và nửa byte thấp (`hash[i / 2] & 0x0f`) khi `i` lẻ. Nhớ rằng trong `verify_eip55`, địa chỉ toàn chữ thường hoặc toàn chữ hoa vẫn được xem là hợp lệ theo quy tắc tương thích ngược của EIP-55 (chỉ báo hiệu là chưa có checksum).
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn checksum_eip55(address: &[u8; 20]) -> String {
    let lower: String = address.iter().map(|b| format!("{:02x}", b)).collect();
    let hash = keccak256(lower.as_bytes());

    let mut out = String::with_capacity(42);
    out.push_str("0x");
    for (i, c) in lower.chars().enumerate() {
        // nibble thứ i của băm: byte i/2, nửa cao nếu i chẵn
        let nibble = if i % 2 == 0 {
            hash[i / 2] >> 4
        } else {
            hash[i / 2] & 0x0f
        };
        if c.is_ascii_digit() {
            out.push(c);
        } else if nibble >= 8 {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
    }
    out
}

pub fn verify_eip55(address: &str) -> bool {
    let s = address.strip_prefix("0x").unwrap_or(address);
    if s.len() != 40 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }
    // Địa chỉ toàn thường hoặc toàn hoa: hợp lệ theo dạng cũ nhưng không có checksum
    if s.chars().all(|c| !c.is_ascii_uppercase()) || s.chars().all(|c| !c.is_ascii_lowercase()) {
        return true;
    }
    checksum_eip55(&address_from_hex(s))[2..] == *s
}

#[test]
fn eip55_matches_the_spec_examples() {
    for a in [
        "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
        "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359",
        "0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB",
        "0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb",
    ] {
        assert_eq!(checksum_eip55(&address_from_hex(a)), a);
        assert!(verify_eip55(a));
    }
    assert!(
        !verify_eip55("0x5AAeb6053F3E94C9b9A09f33669435E7Ef1BeAed"),
        "sai một chữ hoa phải bị từ chối"
    );
    assert!(
        verify_eip55("0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed"),
        "toàn thường: dạng cũ, vẫn hợp lệ"
    );
}

fn main() {
    let raw = address_from_hex("0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed");
    let cs = checksum_eip55(&raw);
    assert_eq!(cs, "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed");
    assert!(verify_eip55(&cs));
    println!("Bài tập 1 OK: EIP-55 checksum = {cs}");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `BTreeMap<u64, Tx1559>` để khóa `nonce` luôn tự động sắp xếp tăng dần — nhờ đó `blocking_nonce` chỉ cần gọi `self.pending.keys().next().copied()` trong $O(\log n)$ hoặc $O(1)$. Khi xử lý nhánh `Some(old)` trong `insert`, lưu ý lấy xong `let old_max_fee = old.max_fee;` ra biến `u128` (`Copy`) trước khi gọi `self.pending.insert(tx.nonce, tx);` để không vấp lỗi mượn chồng chéo `E0502`. Dùng `saturating_mul(100 + self.bump_percent).div_ceil(100)` giúp tính phần trăm tăng làm tròn lên chính xác ngay cả với các mức phí nhỏ không chia hết cho `10`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::BTreeMap;

pub struct PendingPool {
    /// nonce → giao dịch đang chờ; mỗi nonce giữ tối đa một giao dịch
    pub pending: BTreeMap<u64, Tx1559>,
    /// phần trăm tối thiểu phải tăng trên CẢ hai trần phí, ví dụ 10
    pub bump_percent: u128,
}

#[derive(Debug, PartialEq)]
pub enum InsertOutcome {
    Added,
    Replaced { old_max_fee: u128 },
    RejectedUnderpriced,
}

impl PendingPool {
    pub fn insert(&mut self, tx: Tx1559) -> InsertOutcome {
        match self.pending.get(&tx.nonce) {
            None => {
                self.pending.insert(tx.nonce, tx);
                InsertOutcome::Added
            }
            Some(old) => {
                let bumped = |x: u128| x.saturating_mul(100 + self.bump_percent).div_ceil(100);
                // PHẢI tăng đủ CẢ hai trường phí theo quy tắc mempool Geth/Reth
                let enough = tx.max_fee >= bumped(old.max_fee)
                    && tx.max_priority_fee >= bumped(old.max_priority_fee);
                if !enough {
                    return InsertOutcome::RejectedUnderpriced;
                }
                let old_max_fee = old.max_fee;
                self.pending.insert(tx.nonce, tx);
                InsertOutcome::Replaced { old_max_fee }
            }
        }
    }

    /// Nonce nhỏ nhất chưa được xử lý — nếu nó kẹt, mọi nonce cao hơn đều kẹt theo.
    pub fn blocking_nonce(&self) -> Option<u64> {
        self.pending.keys().next().copied()
    }
}

#[test]
fn replacement_needs_both_fees_bumped() {
    let tx = |nonce: u64, fee: u128, tip: u128| Tx1559 {
        chain_id: 1,
        nonce,
        max_priority_fee: tip,
        max_fee: fee,
        gas_limit: 21_000,
        to: None,
        value: 0,
        data: vec![],
    };
    let mut pool = PendingPool {
        pending: BTreeMap::new(),
        bump_percent: 10,
    };
    assert_eq!(pool.insert(tx(5, 100, 10)), InsertOutcome::Added);
    assert_eq!(
        pool.insert(tx(5, 200, 10)),
        InsertOutcome::RejectedUnderpriced,
        "chỉ tăng max_fee vẫn bị từ chối"
    );
    assert_eq!(
        pool.insert(tx(5, 110, 11)),
        InsertOutcome::Replaced { old_max_fee: 100 }
    );
    assert_eq!(pool.insert(tx(6, 150, 20)), InsertOutcome::Added);
    assert_eq!(pool.blocking_nonce(), Some(5));
}

fn main() {
    let tx = |nonce: u64, fee: u128, tip: u128| Tx1559 {
        chain_id: 1,
        nonce,
        max_priority_fee: tip,
        max_fee: fee,
        gas_limit: 21_000,
        to: None,
        value: 0,
        data: vec![],
    };
    let mut pool = PendingPool {
        pending: BTreeMap::new(),
        bump_percent: 10,
    };
    assert_eq!(pool.insert(tx(5, 100, 10)), InsertOutcome::Added);
    assert_eq!(pool.insert(tx(5, 200, 10)), InsertOutcome::RejectedUnderpriced);
    let out = pool.insert(tx(5, 110, 11));
    assert_eq!(out, InsertOutcome::Replaced { old_max_fee: 100 });
    println!("Bài tập 2 OK: {out:?}, blocking_nonce = {:?}", pool.blocking_nonce());
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Hãy viết một hàm phụ `read_len(input: &[u8], base: u8) -> Result<(usize, usize), RlpError>` dùng chung cho cả chuỗi (`base = 0x80`) lẫn danh sách (`base = 0xC0`): nếu `tag <= base + 55`, độ dài là `(tag - base) as usize` và tiêu tốn `1` byte header; ngược lại, đọc `len_of_len = (tag - (base + 55)) as usize` byte kế tiếp, kiểm tra `len_bytes[0] != 0` (`LeadingZeroInLength`) và `len >= 56` (`NonCanonicalLength`). Khi giải mã chuỗi `1` byte ở nhánh `< 0xC0`, nếu `len == 1 && data[0] < 0x80`, lập tức trả về `Err(RlpError::NonCanonicalSingleByte)`. Dùng `checked_add` để cộng `hdr + len` chống tràn số nguyên nếu kẻ tấn công giả mạo độ dài khổng lồ.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RlpError {
    EmptyInput,
    UnexpectedEof,
    TrailingBytes,
    NonCanonicalSingleByte,
    NonCanonicalLength,
    LeadingZeroInLength,
    NonMinimalUint,
    IntegerOverflow,
}

fn read_len(input: &[u8], base: u8) -> Result<(usize, usize), RlpError> {
    let tag = *input.first().ok_or(RlpError::EmptyInput)?;
    let short_limit = base + 55;
    if tag <= short_limit {
        Ok(((tag - base) as usize, 1))
    } else {
        let len_of_len = (tag - short_limit) as usize;
        if input.len() < 1 + len_of_len {
            return Err(RlpError::UnexpectedEof);
        }
        let len_bytes = &input[1..1 + len_of_len];
        if len_bytes[0] == 0 {
            return Err(RlpError::LeadingZeroInLength);
        }
        if len_of_len > std::mem::size_of::<usize>() {
            return Err(RlpError::IntegerOverflow);
        }
        let mut len = 0usize;
        for &b in len_bytes {
            len = (len << 8) | (b as usize);
        }
        if len < 56 {
            return Err(RlpError::NonCanonicalLength);
        }
        Ok((len, 1 + len_of_len))
    }
}

pub fn decode_rlp_prefix(input: &[u8]) -> Result<(Rlp, usize), RlpError> {
    let tag = *input.first().ok_or(RlpError::EmptyInput)?;
    if tag < 0x80 {
        return Ok((Rlp::Bytes(vec![tag]), 1));
    }
    if tag < 0xC0 {
        let (len, hdr) = read_len(input, 0x80)?;
        let end = hdr.checked_add(len).ok_or(RlpError::UnexpectedEof)?;
        if input.len() < end {
            return Err(RlpError::UnexpectedEof);
        }
        let data = &input[hdr..end];
        if len == 1 && data[0] < 0x80 {
            return Err(RlpError::NonCanonicalSingleByte);
        }
        Ok((Rlp::Bytes(data.to_vec()), end))
    } else {
        let (payload_len, hdr) = read_len(input, 0xC0)?;
        let end = hdr.checked_add(payload_len).ok_or(RlpError::UnexpectedEof)?;
        if input.len() < end {
            return Err(RlpError::UnexpectedEof);
        }
        let mut items = Vec::new();
        let mut offset = hdr;
        while offset < end {
            let (item, consumed) = decode_rlp_prefix(&input[offset..end])?;
            items.push(item);
            offset += consumed;
        }
        Ok((Rlp::List(items), end))
    }
}

pub fn decode_rlp_exact(input: &[u8]) -> Result<Rlp, RlpError> {
    let (item, consumed) = decode_rlp_prefix(input)?;
    if consumed != input.len() {
        return Err(RlpError::TrailingBytes);
    }
    Ok(item)
}

pub fn decode_rlp_uint(item: &Rlp) -> Result<u128, RlpError> {
    let Rlp::Bytes(b) = item else {
        return Err(RlpError::NonMinimalUint);
    };
    if b.is_empty() {
        return Ok(0);
    }
    if b[0] == 0 {
        return Err(RlpError::NonMinimalUint);
    }
    if b.len() > 16 {
        return Err(RlpError::IntegerOverflow);
    }
    let mut buf = [0u8; 16];
    buf[16 - b.len()..].copy_from_slice(b);
    Ok(u128::from_be_bytes(buf))
}

pub fn create_address(sender: Address, nonce: u64) -> Address {
    let encoded = Rlp::List(vec![Rlp::Bytes(sender.to_vec()), Rlp::uint(nonce as u128)]).encode();
    keccak256(&encoded)[12..32].try_into().unwrap()
}

pub fn create2_address(sender: Address, salt: [u8; 32], init_code_hash: [u8; 32]) -> Address {
    let mut buf = Vec::with_capacity(85);
    buf.push(0xff);
    buf.extend_from_slice(&sender);
    buf.extend_from_slice(&salt);
    buf.extend_from_slice(&init_code_hash);
    keccak256(&buf)[12..32].try_into().unwrap()
}

#[test]
fn strict_rlp_decoder_and_create_addresses() {
    let tx = Tx1559 {
        chain_id: 1,
        nonce: 42,
        max_priority_fee: 2_000_000_000,
        max_fee: 100_000_000_000,
        gas_limit: 65_000,
        to: Some(address_from_hex("0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48")),
        value: 0,
        data: vec![0xa9, 0x05, 0x9c, 0xbb],
    };
    let payload = tx.signing_payload();
    assert_eq!(payload[0], 0x02);
    let Rlp::List(fields) = decode_rlp_exact(&payload[1..]).unwrap() else {
        panic!("phải giải mã thành danh sách RLP");
    };
    assert_eq!(decode_rlp_uint(&fields[0]), Ok(1));
    assert_eq!(decode_rlp_uint(&fields[1]), Ok(42));
    assert_eq!(decode_rlp_uint(&fields[6]), Ok(0));

    // Chặn các dạng phi chuẩn gây malleability
    assert_eq!(decode_rlp_exact(&[0x81, 0x05]), Err(RlpError::NonCanonicalSingleByte));
    assert_eq!(decode_rlp_exact(&[0xB8, 0x02, b'a', b'b']), Err(RlpError::NonCanonicalLength));
    assert_eq!(decode_rlp_exact(&[0xB9, 0x00, 0x38]), Err(RlpError::LeadingZeroInLength));
    assert_eq!(decode_rlp_exact(&[0x80, 0x01]), Err(RlpError::TrailingBytes));
    assert_eq!(decode_rlp_uint(&Rlp::Bytes(vec![0x00])), Err(RlpError::NonMinimalUint));
    assert_eq!(decode_rlp_uint(&Rlp::Bytes(vec![0x00, 0x01])), Err(RlpError::NonMinimalUint));

    // Vector chuẩn CREATE & EIP-1014 CREATE2
    let sender = address_from_hex("0x6ac7ea33f8831ea9dcc53393aaa88b25a785dbf0");
    assert_eq!(hex(&create_address(sender, 0)), "cd234a471b72ba2f1ccf0a70fcaba648a5eecd8d");
    assert_eq!(hex(&create_address(sender, 1)), "343c43a37d37dff08ae8c4a11544c718abb4fcf8");
    let c2 = create2_address([0u8; 20], [0u8; 32], keccak256(&[0x00]));
    assert_eq!(hex(&c2), "4d1a2e2bb4f88f0250f26ffff098b0b30b26bf38");
}

fn main() {
    let sender = address_from_hex("0x6ac7ea33f8831ea9dcc53393aaa88b25a785dbf0");
    let c1 = create_address(sender, 0);
    let c2 = create2_address([0u8; 20], [0u8; 32], keccak256(&[0x00]));
    assert_eq!(decode_rlp_exact(&[0x81, 0x05]), Err(RlpError::NonCanonicalSingleByte));
    println!(
        "Bài tập 3 OK: CREATE(nonce=0)=0x{}, CREATE2=0x{}",
        hex(&c1),
        hex(&c2)
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Satoshi Nakamoto — *Bitcoin: A Peer-to-Peer Electronic Cash System* (2008) & NIST *FIPS 180-4: Secure Hash Standard (SHA-256)*.
2. Petar Maymounkov & David Mazières — *Kademlia: A Peer-to-Peer Information System Based on the XOR Metric* (IPTPS, 2002) & Miguel Castro, Barbara Liskov — *Practical Byzantine Fault Tolerance* (OSDI, 1999).
3. Gavin Wood — *Ethereum Yellow Paper* (Keccak-256, RLP, EIP-1559), *Ethereum Contract ABI Specification*, & *CosmWasm / Solana Runtime Architecture*.
