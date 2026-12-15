# Chương 72: Hợp đồng thông minh với Rust — CosmWasm & Solana (Smart Contracts in Rust)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate `code/ch72` tự cài môi trường hợp đồng `Store`/`Env`/`MessageInfo` và mô hình tài khoản `split_at_mut` **thuần `std`** không cần node blockchain hay trình giả lập Wasm ngoài; triển khai on-chain thực tế dùng SDK `cosmwasm-std` hoặc `anchor-lang` / `solana-program`.

## Giới thiệu & Mục tiêu học tập

Từ [Chương 70](./chuong_70.md) đến [Chương 71](./chuong_71.md), chúng ta đã xây dựng lõi mật mã của chuỗi khối (SHA-256, cây Merkle, UTXO, Bằng chứng công việc) và lớp mạng ngang hàng P2P (Kademlia, Gossip, đồng thuận Byzantine). Nhưng một chuỗi khối chỉ có khả năng chuyển đồng tiền gốc từ địa chỉ này sang địa chỉ khác vẫn giống một cuốn sổ cái kế toán thụ động. Bước nhảy vọt biến blockchain thành một "máy tính toàn cầu không thể tắt" đến từ **hợp đồng thông minh (*smart contract*)** — những đoạn mã tự thực thi được triển khai trực tiếp lên trạng thái đồng thuận của mạng lưới để quản lý tài sản số, sàn giao dịch phi tập trung hay hợp đồng ký quỹ mà không cần bên trung gian.

Hiện nay, **Rust** là ngôn ngữ lập trình hệ thống thống trị hai hệ sinh thái hợp đồng thông minh lớn nằm ngoài thế giới máy ảo EVM/Solidity: **CosmWasm** (hệ sinh thái Cosmos, biên dịch Rust sang WebAssembly) và **Solana** (biên dịch Rust sang SBF — *Solana Bytecode Format*, một biến thể của eBPF). Cả hai cùng viết bằng Rust 2024, cùng hướng tới hiệu năng cao và an toàn bộ nhớ không trình dọn rác (*zero-GC*), nhưng lại lựa chọn **hai triết lý kiến trúc hoàn toàn trái ngược nhau** về nơi lưu trữ trạng thái và ranh giới ủy quyền:

| Tiêu chí kiến trúc | CosmWasm (Cosmos / WebAssembly) | Solana (SBF / Sealevel) |
|---|---|---|
| **Nơi lưu trữ trạng thái** | Kho khóa–giá trị `Storage` nằm **bên trong** từng hợp đồng | Mọi trạng thái nằm trong các **tài khoản rời** (`Account`) bên ngoài |
| **Quyền sở hữu dữ liệu** | Hợp đồng tự sở hữu kho dữ liệu riêng; hợp đồng khác không đọc/ghi trực tiếp | Chương trình vô trạng thái; chỉ chương trình có `owner == program_id` được sửa `data` |
| **Mô hình thực thi** | Tuần tự theo từng giao dịch chạm tới hợp đồng | **Song song** trên nhiều lõi CPU nếu danh sách tài khoản không xung đột |
| **Điểm vào giao diện** | Tách ba hàm: `instantiate`, `execute` (`DepsMut`), `query` (`Deps`) | Một điểm vào `process_instruction` nhận mảng `&[AccountInfo]` theo vị trí |
| **Lỗ hổng đặc thù** | Sai thứ tự Checks–Effects–Interactions, lỗ hổng kiểm quyền `info.sender` | Thiếu kiểm `is_signer`, `owner`, `is_writable`, `PDA`, hoặc nhầm lẫn kiểu |

Chính sự đối lập kiến trúc này giải thích vì sao một lập trình viên giỏi Rust vẫn có thể gây ra những vụ mất tiền hàng trăm triệu USD nếu mang trực giác từ nền tảng này áp đặt sang nền tảng kia. Lịch sử bảo mật Web3 đã chứng kiến những thảm họa thực tế đau đớn bắt nguồn trực tiếp từ các bẫy thiết kế mà chương này mổ xẻ:

1. **Vụ tấn công Cầu nối Wormhole trên Solana (02/2022 — thiệt hại ~\$320 triệu USD / 120.000 wETH)**: Trong hàm xác minh chữ ký của đội ngũ người giám hộ (*Guardians*), chương trình cầu nối gọi hàm `load_instruction_at` cũ của `solana_program` để đọc dữ liệu từ tài khoản hệ thống `Sysvar::Instructions`, nhưng lại **bỏ quên không kiểm tra xem địa chỉ tài khoản do người gọi truyền vào có đúng là địa chỉ `Sysvar::Instructions` thật hay không** (hàm an toàn `load_instruction_at_checked` có kiểm tra khóa công khai đích). Kẻ tấn công chỉ việc tạo một tài khoản giả mạo chứa sẵn mảng byte giả lập kết quả xác minh chữ ký, truyền tài khoản giả đó vào vị trí `Sysvar` trong giao dịch, và đúc trót lọt 120.000 wETH không có tài sản bảo chứng! Bài học xương máu: **mọi tài khoản do người dùng truyền vào chương trình Solana đều là đầu vào không đáng tin cậy** — thiếu bước xác minh địa chỉ hoặc `owner` là mở toang cửa hậu.
2. **Vụ tấn công Đúc Vô hạn Cashio trên Solana (03/2022 — thiệt hại ~\$52 triệu USD)**: Giao thức stablecoin `CASH` cho phép người dùng nạp token LP thế chấp để đúc stablecoin mới, nhưng lại chỉ kiểm tra lỏng lẻo các tài khoản trung gian mà **không xác minh dây chuyền gốc tin cậy (*root-of-trust*) về đúng `mint` và PDA quy định**. Kẻ tấn công tạo một chuỗi tài khoản giả do chính mình kiểm soát (`FakeAccount` có cùng cấu trúc byte nhưng khác `owner`/PDA nguồn) để đánh lừa chương trình tin rằng tài khoản rác là tài sản thế chấp hợp lệ, đúc vô hạn `CASH` và rút cạn thanh khoản. Đây chính là lý do `CheckAccount::must_be_owned_by` và `CheckAccount::must_be_valid_pda` trong crate `ch72` là hàng rào sống còn không thể bỏ sót.
3. **Tấn công Tái nhập (*Reentrancy*) trên EVM (The DAO 2016 ~\$60 triệu USD; Curve Vyper 2023 ~\$62 triệu USD) và Lá chắn Actor của CosmWasm**: Trên Ethereum/Solidity ([Chương 73](./chuong_73.md)), một hợp đồng có thể gọi đồng bộ sang hợp đồng khác ngay giữa thân hàm; nếu hợp đồng gửi tiền ra ngoài *trước khi* cập nhật số dư về `0`, kẻ nhận có thể gọi ngược lại hàm rút tiền nhiều lần trong cùng một ngăn xếp lời gọi. CosmWasm triệt tiêu hoàn toàn lớp tấn công này ở tầng kiến trúc bằng **mô hình Actor** ([Chương 50](./chuong_50.md)): hàm `execute` tuyệt đối không gọi đồng bộ sang hợp đồng khác mà chỉ trả về `Response { messages, events }` để chuỗi thực thi các thông điệp con *sau khi* khung hàm hiện tại kết thúc. Tuy nhiên, như `TokenCw20::execute(TransferFrom)` và `Escrow` trong chương này chứng minh, kỷ luật **Kiểm tra – Tác động – Tương tác (*Checks–Effects–Interactions*)** vẫn tối quan trọng để tránh làm hỏng trạng thái cục bộ khi có lỗi giữa chừng.
4. **Bẫy Bump Tùy ý (*Non-Canonical Bump*), Va chạm Hạt giống PDA & Nhầm lẫn Kiểu Tài khoản (*Type Confusion*)**: Khi lập trình viên Solana dùng hàm dẫn xuất PDA mà chấp nhận `bump` tùy ý từ người gọi thay vì ép buộc **bump chuẩn (*canonical bump*)**, kẻ tấn công có thể tìm một `bump` nhỏ hơn để tạo ra thêm nhiều địa chỉ PDA hợp lệ cho cùng một danh tính người dùng, vượt mặt quy tắc "mỗi người một két". Tương tự, nếu ghép hai lát cắt hạt giống biến đổi độ dài mà thiếu dấu phân cách (`["ab", "c"]` với `["a", "bc"]`), hoặc lưu hai kiểu dữ liệu có kích thước bằng nhau mà không gắn byte định danh (*discriminator*), kẻ tấn công có thể tráo đổi danh tính tài khoản ngay dưới mũi trình xác thực.

Chương này xây dựng lại hoàn chỉnh cả hai mô hình hợp đồng thông minh — **CosmWasm (`Store`, `TokenCw20`, `Escrow`)** và **Solana (`Account`, `derive_pda`, `CheckAccount`, `CounterProgram`, `schedule_parallel`)** — bằng **Rust 2024 thuần `std`** (không phụ thuộc SDK ngoài, chạy tất định ngoại tuyến và kiểm chứng bởi `32` bài kiểm thử đơn vị) trong crate [code/ch72/src/main.rs](./code/ch72/src/main.rs). Kiến thức của chương nối liền số học chống tràn và biểu diễn byte ([Chương 03](./chuong_03.md)), quy tắc sở hữu, mượn tham chiếu và NLL ([Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md)), kiểu liệt kê và xử lý lỗi `?` ([Chương 10](./chuong_10.md)–[Chương 11](./chuong_11.md)), mô hình hóa bất biến bằng kiểu Typestate ([Chương 20](./chuong_20.md)), macro thủ tục cho `#[entry_point]` và Anchor `#[derive(Accounts)]` ([Chương 23](./chuong_23.md)–[Chương 24](./chuong_24.md)), lưu trữ có thứ tự `BTreeMap` ([Chương 29](./chuong_29.md)–[Chương 30](./chuong_30.md)), mô hình Actor và khóa đọc/ghi `RwLock` ([Chương 50](./chuong_50.md)–[Chương 51](./chuong_51.md)), kiểm thử bất biến ([Chương 55](./chuong_55.md)), nền tảng chuỗi khối/P2P ([Chương 70](./chuong_70.md)–[Chương 71](./chuong_71.md)) và đặt nền trực tiếp cho hệ sinh thái Ethereum cùng thị trường AMM/MEV ở [Chương 73](./chuong_73.md) và [Chương 78](./chuong_78.md) (các thuật ngữ song ngữ được chuẩn hóa tại [Bảng thuật ngữ](./GLOSSARY.md)).

> **Phạm vi mô hình hóa của `code/ch72/src/main.rs`:** Để tập trung tuyệt đối vào mô hình dữ liệu, phân tách quyền hạn và bề mặt lỗ hổng mà vẫn biên dịch độc lập với `0` crate ngoài, `code/ch72/src/main.rs` mô phỏng `Env`, `MessageInfo` và `Store` (thay cho `cosmwasm_std::Storage`), `Account` (thay cho `solana_program::account_info::AccountInfo`), cùng hàm `derive_pda` dùng băm FNV-1a có dấu phân cách `0xFF` (thay cho hàm SHA-256 kết hợp kiểm tra điểm ngoài đường cong Ed25519 thật trên Solana). Các chữ ký hàm thực tế của `cosmwasm-std` và khung Anchor cũng được đối chiếu song hành trong bài để bạn chuyển tiếp thẳng sang dự án thật.

Mục tiêu học tập của chương này:
- Phân biệt mô hình lưu trữ trạng thái khép kín của CosmWasm với mô hình tài khoản rời của Solana.
- Sử dụng hệ thống kiểu bất biến và khả biến để ngăn truy vấn đọc làm biến đổi trạng thái.
- Áp dụng mô hình Actor bất đồng bộ và kỷ luật kiểm tra trước khi ghi nhằm triệt tiêu lỗi tái nhập.
- Kiểm chứng bốn rào chắn bảo mật bắt buộc trên tài khoản Solana cùng byte định danh kiểu.
- Giải thích cơ chế địa chỉ PDA ngoài đường cong Ed25519 và bảo vệ ranh giới hạt giống.
- Mô hình hóa lập lịch song song dựa trên khai báo tài khoản trước và nhận diện nghẽn tài khoản nóng.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy đặt hai mô hình hợp đồng thông minh cạnh nhau qua hình ảnh một **cửa hàng bách hóa tự quản** đối lập với một **ngân hàng có hàng nghìn két sắt rời**, kèm một loại **két sắt không hề có chìa khóa vật lý**:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────────┐
│   COSMWASM (CỬA HÀNG TỰ QUẢN)  vs  SOLANA (NGÂN HÀNG KÉT RỜI)  vs  PDA (KÉT KHÔNG CHÌA)       │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                               │
│  [1] COSMWASM = MỘT CỬA HÀNG CÓ KHO RIÊNG KHÉP KÍN + HỘP THƯ ĐI BẤT ĐỒNG BỘ                   │
│      ┌────────────────────────────────────────┐                                               │
│      │  Hợp đồng CW20 (chủ kho duy nhất)      │   Khách nộp đơn `execute(Transfer)`           │
│      │  ┌──────────────────────────────────┐  │   → Cửa hàng TỰ mở kho `Store` của mình       │
│      │  │ Store: balance:An, balance:Bình  │  │   → Kiểm quyền `info.sender`, sửa hai dòng    │
│      │  └──────────────────────────────────┘  │   → Muốn gọi cửa hàng khác? Bỏ giấy vào hộp   │
│      │  Hộp thư đi (`Response.messages`): [ ] │     `messages`; bưu tá chỉ phát SAU KHI đóng  │
│      └────────────────────────────────────────┘     sổ → CHẶN ĐỨNG TÁI NHẬP (Reentrancy)!     │
│      • Điểm yếu: Chỉ có 1 quầy giao dịch → mọi khách chạm hợp đồng phải xếp hàng TUẦN TỰ.     │
│                                                                                               │
│  [2] SOLANA = NGÂN HÀNG CÓ HÀNG NGHÌN KÉT SẮT RỜI + TỜ KHAI TRUY CẬP TRƯỚC KHI VÀO QUẦY       │
│      [Két An (read/write)]   [Két Bình (write)]   [Két Chi (write)]   [Két Dũng (write)]      │
│             │                        │                   │                    │               │
│      Chương trình KHÔNG chứa số dư bên trong! Chương trình chỉ là bộ quy tắc kiểm tra két.    │
│      Mỗi khách phải KHAI BÁO TRƯỚC danh sách két chạm tới và chế độ Đọc (`ro`) hay Ghi (`rw`):│
│        • Giao dịch 1: An → Bình (chạm Két An, Két Bình)  ┐                                    │
│        • Giao dịch 2: Chi → Dũng (chạm Két Chi, Két Dũng)┘ → KHÔNG ĐỤNG NHAU → CHẠY SONG SONG!│
│      • Cái giá: Khách tự mang két tới quầy! Nhân viên phải TỰ KIỂM 4 thứ trên từng két:       │
│        (1) Khách có ký vào két không (`is_signer`)?                                           │
│        (2) Két có đúng do ngân hàng mình đúc không (`owner == program_id`)?                   │
│        (3) Két có khai báo mở ghi không (`is_writable`)?                                      │
│        (4) Két có đúng nhãn loại & đúng chủ nhân không (`Discriminator` + `PDA`)?             │
│                                                                                               │
│  [3] PDA (PROGRAM DERIVED ADDRESS) = KÉT SẮT NẰM NGOÀI BẢN ĐỒ CHÌA KHÓA HỢP LỆ                │
│      • Mọi ví thường là điểm TRÊN đường cong Ed25519 → luôn tồn tại 1 chìa khóa riêng mở nó.  │
│      • PDA là địa chỉ băm `(hạt giống, bump, ID chương trình)` bị ép nằm NGOÀI đường cong!    │
│      • Hệ quả: KHÔNG AI trên Trái Đất có chìa khóa riêng mở két PDA — chỉ chính chương trình  │
│        sinh ra nó mới được runtime cấp quyền "ký ảo" thay mặt qua `invoke_signed`.            │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
```

Nhìn bức tranh trên, ta thấy ngay vì sao mỗi hệ sinh thái có thế mạnh và vùng nguy hiểm riêng:

- Ở **CosmWasm**, dữ liệu được nhốt chặt sau bức tường của hợp đồng. Không ai có thể lén truyền một bảng số dư giả mạo từ ngoài vào thay thế cho `Store` của bạn. Đổi lại, mọi giao dịch ghi vào cùng hợp đồng phải nối đuôi nhau từng giao dịch một, và nếu bạn gọi hợp đồng ngoài, luồng điều khiển tách thành hai lượt thông điệp bất đồng bộ đòi hỏi bạn kiểm soát chặt trạng thái trung gian.
- Ở **Solana**, việc tách rời hoàn toàn **mã lệnh** (chương trình vô trạng thái) khỏi **dữ liệu** (tài khoản bên ngoài) cho phép bộ lập lịch Sealevel nhìn trước bản đồ xung đột tài khoản và chạy song song hàng nghìn giao dịch trên các lõi CPU khác nhau giống như nhiều giao dịch viên mở các két sắt rời rạc cùng lúc. Nhưng cái giá phải trả là gánh nặng xác minh đổ dồn lên vai lập trình viên: nếu bạn quên kiểm tra một trong bốn lớp khóa của chiếc két mà khách mang tới quầy, kẻ tấn công có thể tráo két giả hoặc mở két của hàng xóm một cách hợp pháp về mặt cú pháp.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc CosmWasm: Cửa vào Định kiểu (`Deps` vs `DepsMut`), Kho KV & Mô hình Actor

Trong `cosmwasm-std` thực tế, một hợp đồng thông minh giao tiếp với máy chủ WebAssembly thông qua đúng ba hàm đầu vào được đánh dấu bằng macro thủ tục `#[entry_point]` ([Chương 23](./chuong_23.md)–[Chương 24](./chuong_24.md)):

```rust,ignore
// Chữ ký chuẩn trong cosmwasm-std 2.x (minh họa API thật, cần phụ thuộc ngoài)
#[entry_point]
pub fn instantiate(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    msg: InstantiateMsg,
) -> Result<Response, ContractError> { /* chạy ĐÚNG MỘT lần lúc khởi tạo */ }

#[entry_point]
pub fn execute(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    msg: ExecuteMsg,
) -> Result<Response, ContractError> { /* thay đổi trạng thái, tiêu tốn gas */ }

#[entry_point]
pub fn query(
    deps: Deps,
    env: Env,
    msg: QueryMsg,
) -> StdResult<Binary> { /* CHỈ ĐỌC — chú ý kiểu `Deps`, không phải `DepsMut` */ }
```

#### Mã hóa quy tắc bảo mật vào hệ thống kiểu (`Deps` vs `DepsMut`)

Điểm sáng thiết kế đầu tiên của CosmWasm là biến quy tắc *"truy vấn chỉ đọc tuyệt đối không được làm thay đổi trạng thái chuỗi"* thành một **định lý được trình biên dịch Rust kiểm chứng tĩnh** thay vì một quy ước ghi trong tài liệu. Hàm `execute` và `instantiate` nhận `DepsMut` (chứa tham chiếu khả biến `&mut dyn Storage`, tương ứng `&mut Store` trong crate `ch72`), còn `query` chỉ nhận `Deps` (chứa `&dyn Storage`, tương ứng `&Store`).

Vì `Deps` không hề chứa bất kỳ phương thức ghi hay xóa nào lên bộ lưu trữ, một lập trình viên dù có vô tình viết nhầm lệnh cập nhật bộ đếm lượt đọc bên trong `query` cũng sẽ bị `rustc` từ chối ngay từ lúc biên dịch ([Chương 20](./chuong_20.md)). Ngược lại, khi đang ở bên trong `execute` và muốn gọi lại một hàm trợ giúp chỉ đọc vốn viết cho `query`, bạn chỉ cần hạ quyền khả biến xuống bất biến qua `deps.as_ref()` (hoặc tự động *reborrow* `&mut Store` xuống `&Store` trong `ch72`) mà không cần sao chép dữ liệu.

#### Phân tách rạch ròi `Env` và `MessageInfo`

Mọi hàm thay đổi trạng thái đều nhận hai ngữ cảnh tách biệt:

- **`Env` (`height`, `timestamp`, `contract_address`)**: Chứa "sự thật của chuỗi khối" do trình xác thực đồng thuận cung cấp. Người gọi không thể giả mạo `env.timestamp` hay `env.height`. Trong hợp đồng `Escrow` của `code/ch72/src/main.rs`, điều kiện hoàn tiền sau hạn chót `env.timestamp < self.deadline` hoàn toàn dựa vào `Env` chứ không bao giờ nhận thời gian từ tham số của người dùng.
- **`MessageInfo` (`sender`, `attached_funds`)**: Chứa danh tính **đã được xác thực bằng chữ ký giao dịch** của người gọi (`info.sender`) và lượng tiền gốc chuỗi khối đính kèm trực tiếp vào lời gọi (`info.attached_funds`). Một quy tắc vàng khi thiết kế `TokenMsg` hoặc `Escrow`: **mọi kiểm tra phân quyền bắt buộc phải đối chiếu với `info.sender`**, tuyệt đối không bao giờ tin vào trường `from` hay `caller` nằm trong payload tin nhắn nếu không có chữ ký ủy quyền kèm theo. (Đó là lý do `TokenMsg::Transfer { recipient, quantity }` không có trường `sender`, còn `TransferFrom { owner, recipient, quantity }` bắt buộc kiểm tra `Self::allowance(store, &owner, &info.sender)` — tức kiểm tra xem `owner` đã thực sự cấp hạn mức cho `info.sender` hay chưa).

#### Bố cục Kho Khóa–Giá trị `Store` & Chuẩn hóa Byte (`Big-Endian`)

Trong `code/ch72/src/main.rs`, kho lưu trữ riêng của từng hợp đồng được mô hình hóa bằng `Store { pub kv: BTreeMap<Vec<u8>, Vec<u8>> }`:

- **Tại sao dùng `BTreeMap` mà không dùng `HashMap`?** Thứ nhất, `BTreeMap` lưu trữ các khóa theo thứ tự từ điển tăng dần, phản ánh đúng cấu trúc cây tiền tố / LSM-Tree của CosmWasm thật nơi hợp đồng thường cần quét theo dải (*range scan*, ví dụ liệt kê tất cả `allowance` của một chủ sở hữu). Thứ hai, duyệt `BTreeMap` hoàn toàn **tất định (*deterministic*)** giữa mọi nút xác thực trên toàn thế giới — một điều kiện tiên quyết của đồng thuận ([Chương 70](./chuong_70.md)–[Chương 71](./chuong_71.md)), bởi chỉ một sự sai khác trong thứ tự duyệt `HashMap` do SipHash ngẫu nhiên cũng có thể làm hỏng chữ ký gốc trạng thái toàn mạng!
- **Tại sao lưu số dư `Money` (`u128`) dưới dạng `to_be_bytes()` (Big-Endian)?** Khi tuần tự hóa các khóa hoặc giá trị số nguyên trong kho KV có sắp xếp từ điển (`BTreeMap`), biểu diễn **Big-Endian** đặt byte trọng số lớn nhất lên đầu, giúp thứ tự so sánh mảng byte từng phần tử trùng khớp với thứ tự giá trị số học tự nhiên (ví dụ `0x00..01 < 0x00..FF`). Đồng thời, `Store::balance` trả mặc định `0` khi chưa có khóa `"balance:<addr>"` thay vì trả lỗi `NotFound`, giúp loại bỏ bước khởi tạo tài khoản rỗng trước khi nhận token.
- **Lưu ý ranh giới khóa chuỗi (`balance:{addr}` vs `allowance:{owner}:{spender}`)**: Trong thực tế sản xuất (như thư viện `cw-storage-plus` dùng `Map<(&Addr, &Addr), Uint128>`), các khóa đa thành phần không nối bằng dấu `:` trần nếu thành phần đầu có thể chứa `:`, mà dùng tiền tố độ dài 2 byte big-endian cho mỗi đoạn khóa để triệt tiêu 100% va chạm khóa giữa `("a:b", "c")` và `("a", "b:c")`. Trong `ch72`, địa chỉ định danh đơn giản không chứa `:`, nên `balance:{addr}` và `allowance:{owner}:{spender}` giữ được mã nguồn gọn mà vẫn phân tách rạch ròi các không gian tên.

#### Mô hình Actor Chống Tái nhập & Kỷ luật Checks–Effects–Interactions (CEI)

Vì sao hầu hết mọi lỗ hổng triệu USD trên Solidity đều gắn với chữ **Reentrancy (tái nhập)**, trong khi hợp đồng CosmWasm miễn nhiễm tự nhiên với tái nhập đồng bộ? Câu trả lời nằm ở **Mô hình Actor** ([Chương 50](./chuong_50.md)):

```text
EVM / SOLIDITY (GỌI ĐỒNG BỘ — DỄ DÍNH TÁI NHẬP)         COSMWASM (MÔ HÌNH ACTOR — CHẶN TÁI NHẬP)
─────────────────────────────────────────────────         ────────────────────────────────────────────
  Contract A::withdraw()                                    Contract A::execute(Withdraw)
    1. Kiểm tra balance[attacker] >= 100                      1. Kiểm tra & trừ balance[attacker] = 0
    2. Gọi đồng bộ attacker.receive()  ──┐                    2. Đóng gói CosmosMsg("send 100 to B")
    3. (CHƯA CHẠY!) balance = 0         │                       vào `Response.messages`
       ▲                                 │                    3. HÀM `execute` KẾT THÚC & LƯU `Store`!
       └── Kẻ tấn công gọi LẠI           │                                │
           A::withdraw() trước khi bước 3 chạy!                           ▼
           → RÚT TIỀN NHIỀU LẦN!                              Runtime CosmWasm MỚI CHẠY `messages`
                                                              (nếu `B` gọi lại `A`, `balance` đã = 0!)
```

Trong `code/ch72/src/main.rs`, trường `Response::messages: Vec<String>` mô phỏng đúng cơ chế hộp thư đi này: phương thức `Escrow::release` hoặc `Escrow::refund` không gọi trực tiếp vào mô-đun ngân hàng giữa chừng, mà đổi `self.state` sang `EscrowState::Released` / `EscrowState::Refunded` trước, rồi **trả về** `Response` mang thông điệp `"send 500 to Seller"`. Chỉ sau khi hợp đồng trả về `Ok(Response)`, chuỗi mới thực thi thông điệp đó — và nếu bất kỳ thông điệp con nào thất bại trong giao dịch thật, toàn bộ thay đổi của cả hợp đồng A lẫn hợp đồng con đều được **hoàn tác nguyên tử (*atomic rollback*)**.

Tuy nhiên, không thể ỷ lại hoàn toàn vào cơ chế rollback của chuỗi! Hãy quan sát chú thích trong `TokenCw20::execute` ở `code/ch72/src/main.rs` (nhánh `TokenMsg::TransferFrom`):
- Nếu bạn trừ `allowance` **trước** khi gọi `Self::sub_balance(store, &owner, quantity)?` và `Self::add_balance(store, &recipient, quantity)?`, rồi ở bước `sub_balance` mới phát hiện `owner` không đủ tiền (`InsufficientFunds`), thì trên một bộ lưu trữ không có rollback giao dịch tự động (như `Store` thuần túy hoặc trong các luồng xử lý cục bộ nhiều bước / SubMsg `ReplyOn::Error` của CosmWasm thật!), hạn mức `allowance` đã bị trừ oan!
- Bằng cách đặt thứ tự **Checks** (kiểm tra `limit >= quantity`, `sub_balance`, `add_balance` / tràn số) hoàn tất trước khi cập nhật `key_allowance`, hàm bảo đảm bất biến `failed_transfer_does_not_consume_allowance`: thất bại không bao giờ để lại tàn dư trạng thái nửa vời.

Hãy theo dõi vết bộ nhớ Stack/Heap và quy tắc mượn `[R W O]` của `Store`, `TokenCw20` và nguyên nhân lỗi `E0502` trong sơ đồ dưới đây:

```text
SƠ ĐỒ BỘ NHỚ & QUYỀN MƯỢN [R W O] TRONG `Store` VÀ `TokenCw20::execute(TransferFrom)`
───────────────────────────────────────────────────────────────────────────────────────────────

  STACK (khung hàm `execute`)                   HEAP (`Store::kv: BTreeMap<Vec<u8>, Vec<u8>>`)
  ┌──────────────────────────────────┐          ┌────────────────────────────────────────────────────────┐
  │ store: &mut Store   [R W -]      │─────────►│  "allowance:An:San" ──► [0, ..., 0, 0x01, 0xF4] (500)  │
  │ info: &MessageInfo  [R - -]      │          │  "balance:An"       ──► [0, ..., 0, 0x03, 0xE8] (1000) │
  │   └─ sender: "San"               │          │  "balance:Binh"     ──► (chưa tồn tại → 0)             │
  │ limit: u128 = 500   (Copy!)      │          │  "total_supply"     ──► [0, ..., 0, 0x03, 0xE8] (1000) │
  └──────────────────────────────────┘          └────────────────────────────────────────────────────────┘

  TẠI SAO `Store::balance` PHẢI ĐỌC RA `u128` (`Copy`) TRƯỚC KHI CHO PHÉP `store.set(...)`?
    • ❌ Nếu giữ tham chiếu:
        let b_ref: Option<&Vec<u8>> = store.get(b"balance:An");  // ◄── mượn BẤT BIẾN `store` [R - -]
        store.set_balance("An", 700);                            // ◄── 💥 LỖI E0502! Vì `b_ref` vẫn còn sống
        println!("{:?}", b_ref);                                 //     khi `set_balance` đòi `&mut store`!
    • ✅ Đúng chuẩn (`Store::balance`):
        let available: u128 = store.balance("An");               // ◄── giải mã 16 byte big-endian → `u128` (`Copy`)
        // Lượt mượn `&store` kết thúc ngay tại dấu `;`!
        store.set_balance("An", available - 300);                // ◄── `&mut store` hoàn toàn hợp lệ!

  TRÌNH TỰ AN TOÀN TRONG `TokenMsg::TransferFrom`:
    1. `let limit = Self::allowance(store, &owner, &info.sender);`   (Kiểm hạn mức: `limit >= quantity`)
    2. `Self::sub_balance(store, &owner, quantity)?;`                (Kiểm `quantity > 0` & số dư `owner >= quantity`)
    3. `Self::add_balance(store, &recipient, quantity)?;`            (Kiểm tràn `checked_add` sang `ContractError::Overflow`)
    4. `store.set(key_allowance, &(limit - quantity).to_be_bytes());`(Chỉ ghi hạn mức mới KHI 1-2-3 ĐỀU THÀNH CÔNG!)
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba câu hỏi cốt lõi về mô hình CosmWasm trước khi chuyển sang kiến trúc Solana:

1. Giả sử một hàm `query_vip_discount` trong hợp đồng CosmWasm thật có chữ ký `pub fn query_vip_discount(deps: Deps, user: String) -> StdResult<u64>`. Trong thân hàm, lập trình viên muốn tăng bộ đếm `QUERY_COUNT` lưu trong `deps.storage` mỗi khi có người gọi để thu thập thống kê. Trình biên dịch `rustc` phản ứng thế nào, và tại sao?
2. Trong `Escrow::refund(&mut self, env: &Env, info: &MessageInfo)` ở `code/ch72/src/main.rs`, tại sao hàm đặt nhánh `if self.state != EscrowState::Holding { return Err(ContractError::AlreadySettled); }` lên dòng đầu tiên, và tại sao kẻ tấn công không thể dùng kỹ thuật tái nhập đồng bộ để chạy hàm `refund` hai lần trên CosmWasm thật?
3. Trong `TokenCw20::execute`, nhánh `TokenMsg::Burn` viết `let new = Self::total_supply(store) - quantity;` sau khi đã gọi `Self::sub_balance(store, &info.sender, quantity)?;`. Điều gì giúp dòng trừ đó không bị underflow khi chạy bình thường, nhưng tại sao trong thực tế sản xuất ta vẫn nên ưu tiên dùng `checked_sub`?

- **Phân tích**:
  1. `rustc` lập tức từ chối biên dịch với lỗi `E0596` (không thể mượn khả biến trường nằm sau tham chiếu bất biến `&dyn Storage` bên trong `Deps`). Nhờ `Deps` chỉ bọc tham chiếu đọc `&dyn Storage`, quy tắc không làm biến đổi trạng thái trong truy vấn được bảo đảm 100% ở thời gian biên dịch. (Nếu muốn gọi lại logic của `query` từ bên trong `execute(deps: DepsMut, ...)`, lập trình viên dùng `deps.as_ref()` để hạ cấp `DepsMut` thành `Deps`).
  2. Kiểm tra `self.state != EscrowState::Holding` ở dòng đầu tiên chặn mọi nỗ lực giải ngân hoặc hoàn tiền lần thứ hai (`AlreadySettled`) sau khi hợp đồng đã kết thúc vòng đời. Trên CosmWasm thật, ngay cả khi `refund` đính kèm một `BankMsg::Send` gửi tiền tới một hợp đồng độc hại bên ngoài, thông điệp đó chỉ được runtime thực thi *sau khi* hàm `execute` hiện tại đã cập nhật `state = Refunded` vào `Storage` và trả kết quả về xong xuôi — vì thế nếu hợp đồng độc hại có phát ngược lại thông điệp gọi `refund` ở lượt sau, nó sẽ đọc thấy `state == Refunded` và bị chặn ngay lập tức.
  3. Bởi vì bất biến của `TokenCw20` bảo đảm `total_supply >= tổng mọi số dư >= balance(sender) >= quantity`, nên sau khi `sub_balance` thành công thì `total_supply >= quantity`. Tuy nhiên, nếu một lỗ hổng ở hàm khác (hoặc một hàm mint/sửa kho bị sai sót khi nâng cấp hợp đồng) làm mất đồng bộ giữa `total_supply` và tổng số dư, phép trừ `-` trần sẽ gây panic ở chế độ debug (hoặc trên Wasm gây trap làm giao dịch thất bại khó hiểu) thay vì trả lỗi nghiệp vụ rõ ràng `ContractError::Overflow` / `InsufficientFunds`. Dùng `checked_sub(quantity).ok_or(...)?` luôn an toàn và tường minh hơn.

</details>

---

### 2. Kiến trúc Solana: Chương trình Vô trạng thái, Tài khoản Rời & Bốn Lớp Kiểm tra Sinh tử

Nếu CosmWasm giống một tập hợp các cửa hàng tự quản mỗi nơi tự giữ sổ sách riêng, thì **Solana đảo ngược hoàn toàn kiến trúc đó**: trên Solana, một **chương trình (*Program*) là mã thực thi thuần túy không chứa trạng thái (*stateless*)** (`is_executable == true`, mã SBF bất biến sau khi triển khai trừ khi còn khóa nâng cấp). Mọi dữ liệu — từ số dư lamports (`1 SOL = 10^9 lamports`), cấu hình giao thức cho đến trạng thái hợp đồng ký quỹ — đều được lưu trong các **tài khoản (*Account*)** riêng biệt nằm ngoài chương trình.

Khi một người dùng gửi giao dịch lên mạng Solana, giao dịch đó buộc phải liệt kê đầy đủ **mảng các tài khoản** mà lệnh sẽ chạm tới (`&[AccountInfo]`, được mô hình hóa thành `account: &mut [Account]` trong `code/ch72/src/main.rs`), kèm hai cờ quyền hạn trên từng tài khoản: `is_signer` (người sở hữu khóa riêng của tài khoản này có ký vào giao dịch không) và `is_writable` (giao dịch có khai báo ý định ghi vào tài khoản này không).

```text
CẤU TRÚC MỘT `Account` TRÊN SOLANA (VÀ TRONG `code/ch72/src/main.rs`)
┌─────────────────────────────────────────────────────────────────────────────┐
│  address       : Address    (Khóa công khai 32 byte hoặc PDA ngoài Ed25519) │
│  owner         : Address    (ID của CHƯƠNG TRÌNH sở hữu tài khoản này!)     │
│  lamports      : u64        (Số dư SOL tính bằng lamport; 1 SOL = 10^9)     │
│  data          : Vec<u8>    (Mảng byte thô chứa trạng thái tuần tự hóa)     │
│  is_signer     : bool       (Giao dịch có chữ ký Ed25519 hợp lệ không?)     │
│  is_writable   : bool       (Giao dịch có đăng ký khóa ghi trước không?)    │
│  is_executable : bool       (Đây là mã chương trình hay hộp chứa dữ liệu?)  │
└─────────────────────────────────────────────────────────────────────────────┘
```

#### Quy tắc sở hữu ở tầng Runtime Solana

Mạng lưới Solana ép buộc một số bất biến phần cứng ở tầng runtime (Sealevel VM) ngay sau khi chương trình chạy xong:
1. Chỉ chương trình có mã khớp `account.owner == program_id` mới được phép sửa đổi mảng byte `account.data` hoặc **trừ** `account.lamports`. (Bất kỳ chương trình nào cũng được phép *cộng thêm* `lamports` cho tài khoản bất kỳ, nhưng tuyệt đối không thể rút `lamports` từ tài khoản do chương trình khác sở hữu — ngoại trừ việc yêu cầu chủ sở hữu gốc thực hiện qua CPI, chẳng hạn nhờ `SystemProgram` trừ lamports từ ví người dùng thông thường).
2. Tổng `lamports` của tất cả các tài khoản đầu vào trước và sau lệnh phải được bảo toàn nguyên vẹn (`sum(before) == sum(after)`).
3. Không được thay đổi trường `data` hoặc `lamports` của bất kỳ tài khoản nào có `is_writable == false`.

Tuy nhiên, **những gì runtime không làm thay bạn mới là nơi tiền bị mất!** Runtime không hề biết rằng tài khoản ở vị trí `account[1]` phải là bộ đếm của `account[0]`, cũng không biết cấu trúc `data` bên trong `account[1]` được sinh ra bởi chương trình bạn hay do kẻ tấn công tự đóng gói dữ liệu giả trong một tài khoản thuộc sở hữu của chương trình kẻ tấn công!

#### Bốn (+1) lớp kiểm tra bắt buộc của Solana (`CheckAccount`)

Hãy đối chiếu từng phương thức trong `CheckAccount` và `CounterProgram::increment` của `code/ch72/src/main.rs` với năm lớp lỗ hổng kinh điển ngoài đời thực:

| Lớp kiểm tra bắt buộc | Phương thức trong `ch72` | Điều gì xảy ra nếu lập trình viên BỎ QUÊN? |
|---|---|---|
| **1. Kiểm chữ ký (`is_signer`)** | `CheckAccount::must_be_signer(&owner)` | Bất kỳ ai cũng có thể nhét địa chỉ ví của tỷ phú vào vị trí `account[0]` mà không cần chữ ký, rồi kích hoạt lệnh rút tiền hoặc sửa trạng thái thay cho nạn nhân! |
| **2. Kiểm chủ sở hữu (`owner`)** | `CheckAccount::must_be_owned_by(counter, COUNTER_PROGRAM_ID)` | **Lỗ hổng Tài khoản Giả mạo (*Account Substitution*)**: Kẻ tấn công triển khai một chương trình rác của riêng mình, tạo tài khoản có mảng `data` giống hệt bố cục struct của bạn (ví dụ ghi sẵn số dư `1_000_000_000`), rồi đưa vào giao dịch. Chương trình của bạn đọc `data` giả đó mà ngỡ là thật! |
| **3. Kiểm quyền ghi (`is_writable`)** | `CheckAccount::must_be_writable(counter)` | Dù runtime sẽ từ chối giao dịch khi kết thúc nếu ghi vào tài khoản chỉ-đọc, việc kiểm tra sớm giúp báo lỗi rõ ràng (`ReadOnlyAccount`) trước khi tốn chi phí tính toán hoặc CPI. |
| **4. Kiểm định danh kiểu (*Discriminator*)** | Byte đầu tiên hoặc `8` byte băm ở đầu `account.data` | **Lỗ hổng Nhầm lẫn Kiểu (*Account Type Confusion*)**: Giả sử chương trình bạn sở hữu cả `struct UserAccount { owner: Pubkey, balance: u64 }` lẫn `struct AdminPool { authority: Pubkey, fee_rate: u64 }` — hai kiểu đều thuộc `program_id` của bạn và có kích thước giống hệt nhau (`40` byte)! Nếu không gắn thẻ định danh ở đầu `data`, kẻ tấn công có thể đưa một `UserAccount` (nơi chính hắn là `owner`) vào vị trí `AdminPool` để qua mặt kiểm tra quyền quản trị! |
| **5. Kiểm địa chỉ PDA nguồn gốc** | `CheckAccount::must_be_valid_pda(counter, &[b"counter", owner.address.as_bytes()], COUNTER_PROGRAM_ID)` | **Lỗ hổng Tráo đổi Tài khoản Hợp lệ giữa Hai Người dùng**: Hãy xem bài test `rejects_using_someone_elses_counter` trong `code/ch72/src/main.rs`! Kẻ tấn công ký hợp lệ bằng ví của chính mình (`is_signer == true`), và đưa bộ đếm *của Bình* (`owner == COUNTER_PROGRAM_ID`, `is_writable == true`) vào `account[1]`. Cả ba phép kiểm 1, 2, 3 đều **VƯỢT QUA**! Chỉ phép kiểm số 5 — tái tính PDA từ hạt giống của chính người ký `owner.address` — mới phát hiện ra `account[1]` là của Bình chứ không phải của An! |

#### Từ kiểm tra thủ công sang Anchor (`#[derive(Accounts)]`)

Viết bằng tay 5 phép kiểm này cho mỗi 10 tài khoản trong mỗi lệnh của một giao thức DeFi phức tạp rất dễ sót một dòng — và chỉ sót một dòng là đủ để lặp lại thảm họa Wormhole hay Cashio. Đó là lý do khung phát triển **Anchor** ra đời và trở thành chuẩn mực công nghiệp trên Solana. Sử dụng **macro thủ tục (*procedural macro*)** ([Chương 23](./chuong_23.md)–[Chương 24](./chuong_24.md)), Anchor cho phép bạn **khai báo** ràng buộc ngay trên struct ngữ cảnh tài khoản, rồi tự động sinh ra toàn bộ mã kiểm tra ở thời gian biên dịch:

```rust,ignore
// Mã khai báo trong Anchor (minh họa SDK thật):
#[derive(Accounts)]
pub struct Increment<'info> {
    pub owner: Signer<'info>, // ◄── Tự động ép `is_signer == true`
    #[account(
        mut,                  // ◄── Tự động ép `is_writable == true`
        seeds = [b"counter", owner.key().as_ref()], // ◄── Tự động ép đúng PDA của `owner`
        bump,                 // ◄── Tự động kiểm tra Canonical Bump!
    )]
    pub counter: Account<'info, CounterData>, // ◄── Tự động ép `owner == program_id` VÀ kiểm `8`-byte Discriminator!
}
```

Cái gì được đẩy vào hệ thống kiểu (`Signer<'info>`, `Account<'info, T>`) và macro khai báo thì lập trình viên **không thể vô tình quên**. (Bạn sẽ tự tay xây dựng một bộ kiểm tra khai báo `check_all` hỗ trợ `Discriminator` kiểu Anchor thu nhỏ ngay trong Bài tập 2 ở cuối chương!).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy suy luận cẩn thận ba tình huống bảo mật thực tế trên Solana trước khi đi tiếp vào cơ chế PDA:

1. Quan sát kỹ hàm `CounterProgram::increment` trong `code/ch72/src/main.rs`: giả sử một lập trình viên đã viết đủ `must_be_signer(&owner)`, `must_be_writable(counter)` và `must_be_owned_by(counter, COUNTER_PROGRAM_ID)`, nhưng lại **xóa mất** lời gọi `must_be_valid_pda(...)`. Kẻ tấn công An có thể làm gì trong hệ thống, và vì sao 3 phép kiểm đầu tiên không phát hiện được?
2. Một chương trình Solana dùng chung một `program_id` cho hai cấu trúc trạng thái đều dài đúng `40` byte: `EscrowConfig { authority: [u8; 32], timeout: u64 }` và `UserBalance { owner: [u8; 32], amount: u64 }`. Cả hai không dùng PDA mà tạo tài khoản ngẫu nhiên do chương trình sở hữu, không gắn byte định danh ở đầu `data`. Lập trình viên đã kiểm tra `is_signer`, `is_writable` và `owner == program_id`. Kẻ tấn công khai thác bằng cách nào?
3. Trong hàm `CounterProgram::transfer_lamports(owner, recipient, v)` trong `code/ch72/src/main.rs`, tại sao cả `owner` lẫn `recipient` đều phải kiểm tra `must_be_writable` mặc dù `recipient` chỉ được cộng thêm tiền chứ không bị trừ bớt?

- **Phân tích**:
  1. Kẻ tấn công An tự tạo một giao dịch hợp lệ trong đó `account[0]` là ví của **An** (An ký thật nên `is_signer == true`), còn `account[1]` là tài khoản bộ đếm **của Bình**! Vì tài khoản bộ đếm của Bình thực sự được tạo bởi `CounterProgram` (`owner == COUNTER_PROGRAM_ID`) và được đánh dấu `is_writable = true` trong giao dịch, cả 3 hàm `must_be_signer`, `must_be_writable`, và `must_be_owned_by` đều trả về `Ok(())`. Kết quả là An tăng hoặc làm hỏng trạng thái tài khoản của Bình mà không cần chữ ký của Bình! (Trong một giao thức ngân hàng, thiếu kiểm tra PDA hoặc liên kết `has_one = owner` đồng nghĩa với việc ai cũng rút được két của người khác chỉ bằng cách tự ký vào vị trí `account[0]`).
  2. Kẻ tấn công khởi tạo một tài khoản `UserBalance` bình thường mà chính hắn là `owner` (đặt 32 byte đầu tiên là khóa công khai của kẻ tấn công). Sau đó, khi gọi lệnh quản trị yêu cầu truyền vào `EscrowConfig`, kẻ tấn công truyền chính tài khoản `UserBalance` của hắn vào! Vì cả hai tài khoản đều thuộc `owner == program_id` và có độ dài đúng `40` byte, chương trình đọc 32 byte đầu của `UserBalance` và tưởng đó là `EscrowConfig.authority`, công nhận kẻ tấn công là quản trị viên tối cao! Đây chính là lỗ hổng **Account Type Confusion** — được chặn triệt để bằng cách đặt một byte (hoặc 8 byte băm tên kiểu như Anchor) làm **Discriminator** ở đầu `account.data`.
  3. Bởi vì mọi sửa đổi số dư `lamports` — dù là tăng lên hay giảm xuống — đều làm thay đổi dữ liệu trạng thái của tài khoản đó trong sổ cái! Để bộ lập lịch song song Sealevel không cho một giao dịch khác đọc dữ liệu cũ hoặc ghi đè cùng lúc lên tài khoản `recipient`, giao dịch bắt buộc phải khai báo `recipient` ở chế độ ghi (`is_writable = true`). Nếu không kiểm tra trước, runtime Solana sẽ hủy giao dịch ở cuối lệnh vì vi phạm quy tắc tài khoản chỉ-đọc.

</details>

---

### 3. PDA (Program Derived Address): Hình học Đường cong Ed25519, Canonical Bump & Bẫy Ranh giới Hạt giống

Một câu hỏi tự nhiên lập tức xuất hiện khi học kiến trúc Solana: *Nếu một chương trình không có trạng thái và mọi tài khoản thường đều đòi hỏi chữ ký Ed25519 từ khóa riêng, thì làm thế nào để một hợp đồng ký quỹ (Escrow) hoặc một hồ thanh khoản AMM ([Chương 78](./chuong_78.md)) tự giữ tiền và chỉ xuất tiền ra theo luật của mã lệnh, mà **không một con người nào (kể cả nhà phát triển) nắm giữ chìa khóa riêng rút trộm được**?*

Câu trả lời của Solana là **PDA — Program Derived Address (*Địa chỉ dẫn xuất từ chương trình*)**:

```text
KHÔNG GIAN ĐỊA CHỈ 32-BYTE TRÊN SOLANA (HÌNH HỌC ED25519)
───────────────────────────────────────────────────────────────────────────────────────────────

   Tất cả chuỗi 32 byte có thể (2^256 điểm):
   ┌───────────────────────────────────────────────┬───────────────────────────────────────────┐
   │  TRÊN ĐƯỜNG CONG ED25519 (~50%)               │  NGOÀI ĐƯỜNG CONG ED25519 (~50%)          │
   │                                               │                                           │
   │  • Ví người dùng bình thường (An, Bình...)    │  ★ ĐỊA CHỈ PDA NẰM Ở ĐÂY!                 │
   │  • Công thức: P = k · G                       │  • KHÔNG tồn tại khóa riêng `k` nào thỏa  │
   │  • Tồn tại khóa riêng `k` để ký Ed25519       │    mãn phương trình đường cong!           │
   │  • BỊ `create_program_address` TỪ CHỐI!       │  • Chỉ chương trình dẫn xuất ra nó mới    │
   └───────────────────────────────────────────────┴───────────────────────────────────────────┘
                                                           ▲
                                                           │  Hàm `find_program_address`:
   Băm SHA-256(seeds || [bump] || program_id || "ProgramDerivedAddress")
   Thử `bump = 255` → nằm trên đường cong? Giảm `bump = 254` → ... → dừng ngay tại `bump` đầu tiên
   rơi NGOÀI đường cong! Đó là CANONICAL BUMP (Bump Chuẩn).
```

Ba cơ chế then chốt tạo nên sức mạnh và cũng là cạm bẫy bảo mật của PDA:

1. **Tại sao phải "nằm ngoài đường cong Ed25519"?**
   Nếu địa chỉ két tiền của hợp đồng tình cờ rơi *trên* đường cong Ed25519, về mặt toán học luôn tồn tại một khóa riêng $k$ tương ứng (dù khó đoán ra từ hàm băm, nhưng không chứng minh được là không tồn tại), và hàm tạo PDA của Solana cố tình **từ chối** mọi điểm nằm trên đường cong! Bằng cách ép địa chỉ nằm **ngoài đường cong** qua biến thử `bump` (`u8`), ta có một chứng minh toán học tuyệt đối: **không tồn tại bất kỳ chữ ký Ed25519 hợp lệ nào trên đời có thể mở khóa địa chỉ này**. Cách duy nhất để "ký" cho một PDA là thông qua hàm gọi chéo chương trình `invoke_signed(&ix, &accounts, &[&[b"counter", owner.as_bytes(), &[bump]]])` từ **chính chương trình có `program_id` khớp với tham số băm**: lúc đó runtime Solana tự tính lại `SHA-256(seeds || bump || caller_program_id || "ProgramDerivedAddress")`, thấy khớp với địa chỉ đích, nên tự động bật cờ `is_signer = true` cho tài khoản PDA đó trong suốt lời gọi CPI!

2. **Bẫy Non-Canonical Bump (Chấp nhận `bump` tùy ý từ người gọi)**:
   Xác suất một hàm băm rơi ngoài đường cong xấp xỉ $50\%$. Do đó, với cùng một cặp hạt giống `[b"vault", user_pubkey]`, trong dải `bump = 255` xuống `0`, trung bình có khoảng **128 giá trị `bump` khác nhau** cùng cho ra các địa chỉ PDA hợp lệ nằm ngoài đường cong!
   - Giá trị `bump` **lớn nhất** hợp lệ tìm thấy khi quét từ `255` xuống `0` gọi là **Canonical Bump (*Bump chuẩn*)**.
   - Nếu một chương trình nhận `bump: u8` từ tham số người dùng và chỉ gọi `Pubkey::create_program_address(&[b"vault", user, &[bump]], program_id)` mà không xác nhận đó là canonical bump, kẻ tấn công có thể mở **128 tài khoản vault khác nhau** bằng các giá trị `bump = 254, 252, ...` để nhận thưởng nhiều lần hoặc lách giới hạn tài khoản! Do đó, quy tắc chuẩn là luôn dùng `find_program_address` lúc khởi tạo và **lưu luôn `canonical_bump` vào dữ liệu tài khoản** để các lệnh sau tái tạo nhanh bằng `create_program_address` với đúng `bump` đã lưu (tiết kiệm chi phí Compute Units trên chuỗi).

3. **Bẫy Va chạm Ranh giới Hạt giống (*Seed Boundary Collision*)**:
   Hãy nhìn kỹ hàm `derive_pda` trong `code/ch72/src/main.rs`:
   ```rust,ignore
   for part in seeds {
       for &b in *part { /* trộn từng byte */ }
       h ^= 0xFF; // ◄── Dấu phân cách giữa các hạt giống!
       h = h.wrapping_mul(0x100000001b3);
   }
   ```
   Nếu thiếu dấu phân cách `0xFF` (tức chỉ nối thẳng các mảng byte lại với nhau), cặp hạt giống `&[b"ab", b"c"]` và cặp `&[b"a", b"bc"]` sẽ tạo ra **cùng một dãy byte `b"abc"` và sinh ra trùng hệt một địa chỉ PDA**! Bài kiểm thử `pda_distinguishes_seed_boundaries` trong `code/ch72/src/main.rs` khóa chặt bất biến này. Trên Solana thật, hàm `Pubkey::find_program_address` băm nối tiếp các lát cắt hạt giống liên tiếp nhau mà không tự chèn dấu phân cách — vì vậy khi thiết kế chương trình thật với nhiều hạt giống chuỗi có độ dài thay đổi, lập trình viên bắt buộc phải chèn chuỗi hằng cố định xen giữa (ví dụ `[b"order", user.as_ref(), b":", order_name.as_bytes()]`) hoặc dùng định danh có độ dài cố định (`Pubkey` 32 byte, `u64` 8 byte).

#### Vết Bộ nhớ & Mượn Lát cắt Không Trùng Lặp (`split_at_mut`)

Khi thao tác trực tiếp trên mảng tài khoản `account: &mut [Account]` ở Solana (chẳng hạn chuyển tiền giữa `account[0]` và `account[1]` trong `CounterProgram::transfer_lamports`), bạn chạm thẳng vào quy tắc **Aliasing XOR Mutability** của Rust ([Chương 07](./chuong_07.md)):

```text
VẾT SỞ HỮU & MƯỢN [R W O] KHI CHUYỂN LAMPORTS TRÊN `account: &mut [Account]`
───────────────────────────────────────────────────────────────────────────────────────────────

  STACK (khung hàm)                             HEAP (`Vec<Account>` bộ đệm liên tiếp)
  ┌──────────────────────────────────┐          ┌───────────────────────┬───────────────────────┐
  │ account: &mut [Account]          │─────────►│ [0] Account (An)      │ [1] Account (PDA)     │
  │   (ptr, len = 2)                 │          │   lamports: 100       │   lamports: 100       │
  └──────────────────────────────────┘          └───────────────────────┴───────────────────────┘
                                                            ▲                       ▲
  [X] GỌI TRỰC TIẾP `transfer_lamports(&mut account[0], &mut account[1], 30)`:        │
     Trình biên dịch `rustc` KHÔNG phân tích giá trị chỉ số `0 != 1` trong toán tử `[...]`.
     Cả hai đều mượn `&mut account` trên CÙNG một lát cắt → 💥 LỖI `E0499`!

  ✅ DÙNG `let (left, right) = account.split_at_mut(1);`:
     ┌───────────────────────────────┐          ┌──────────────────────────────────────────────┐
     │ left: &mut [Account] (len=1)  │─────────►│ [0] Account (An)      │ [1] Account (PDA)    │
     │ right: &mut [Account] (len=1) │───────┐  └───────────────────────┴──────────▲───────────┘
     └───────────────────────────────┘       └─────────────────────────────────────┘
     `split_at_mut(1)` chia slice thành HAI VÙNG BỘ NHỚ RỜI NHAU ĐỘC LẬP! Không sao chép Heap!
     Giờ `transfer_lamports(&mut left[0], &mut right[0], 30)` hoàn toàn hợp lệ tĩnh!

  ⚠️ LƯU Ý RUNTIME SOLANA (`RefCell::try_borrow_mut_data()`):
     Trong `solana_program` thật, `AccountInfo` bọc dữ liệu bằng `Rc<RefCell<&mut [u8]>>` để cho phép
     tạo nhiều `AccountInfo`. Nếu cùng một tài khoản xuất hiện 2 lần trong danh sách tài khoản truyền
     vào và bạn gọi `a.try_borrow_mut_data()?` rồi chưa thả `RefMut` mà lại gọi tiếp `b.try_borrow_mut_data()?`,
     Solana trả về lỗi runtime `AccountBorrowFailed`! Giải pháp: kiểm tra trùng khóa hoặc đóng khung `{ ... }`!
```

---

### 4. Lập lịch Song song Sealevel vs Thực thi Tuần tự CosmWasm/EVM (`schedule_parallel`)

Tại sao Solana chấp nhận sự phức tạp của việc bắt người dùng khai báo trước toàn bộ danh sách tài khoản (`AccountMeta`) trong mỗi giao dịch, thay vì cho phép chương trình tự mở bất kỳ tài khoản nào bằng khóa chuỗi như `Store::get` của CosmWasm hay `mapping` của Solidity?

Câu trả lời nằm ở **động cơ thực thi song song Sealevel**. Trong CosmWasm hoặc EVM, một hợp đồng có thể tính động khóa truy cập ở giữa lúc chạy (ví dụ đọc địa chỉ đích từ một trường dữ liệu rồi mới tra số dư của địa chỉ đó). Vì máy ảo **không biết trước** hai giao dịch sẽ đọc và ghi những ô nhớ nào trước khi thực sự chạy chúng, các trình xác thực trên chuỗi buộc phải chạy từng giao dịch **tuần tự một-một** (hoặc phải chạy lạc quan kiểu *optimistic parallel execution* rồi hủy-chạy-lại khi xung đột).

Ngược lại, trên Solana, toàn bộ tập hợp tài khoản đọc (`is_writable == false`) và ghi (`is_writable == true`) đều **được khai báo tĩnh ngay trong tiêu đề giao dịch**. Mô hình này chính xác là **khóa đọc/ghi `RwLock` ([Chương 50](./chuong_50.md)–[Chương 51](./chuong_51.md)) được nâng lên quy mô toàn mạng lưới, nhưng giải quyết trước khi chạy**:

- **Đọc – Đọc (Read–Read)**: Nhiều giao dịch cùng đọc một tài khoản chung chỉ-đọc (ví dụ đọc giá tham chiếu từ tài khoản Oracle Pyth hoặc đọc thông số chương trình hệ thống) **không xung đột** và chạy song song hoàn toàn trên các nhân CPU khác nhau!
- **Đọc – Ghi hoặc Ghi – Ghi (Read–Write / Write–Write)**: Chỉ cần có **ít nhất một** giao dịch đánh dấu `is_writable == true` trên cùng một địa chỉ tài khoản, hai giao dịch đó **xung đột** và buộc phải xếp sang hai lô (*batch*) tuần tự khác nhau.

Hàm `schedule_parallel(transactions: &[Vec<Address>]) -> ParallelAnalysis` trong `code/ch72/src/main.rs` mô hình hóa gọn gàng bài toán lập lịch theo lô này (giả định mọi tài khoản trong danh sách đều là tài khoản ghi để làm nổi bật đường biên xung đột). Hãy theo dõi chính xác cách `schedule_parallel` nén `5` giao dịch trong `main()` xuống còn `2` lô song song:

```text
ĐỒ THỊ XUNG ĐỘT & PHÂN LÔ SONG SONG TRONG `schedule_parallel` (`code/ch72/src/main.rs`)
───────────────────────────────────────────────────────────────────────────────────────────────

  Đầu vào `txs` (tài khoản ghi):
    Tx 0: [ "A", "B" ]
    Tx 1: [ "C", "D" ]   ◄── Không chạm "A" hay "B"
    Tx 2: [ "B", "E" ]   ◄── Đụng "B" với Tx 0!
    Tx 3: [ "F", "G" ]   ◄── Không chạm "A", "B", "C", "D"
    Tx 4: [ "A", "F" ]   ◄── Đụng "A" với Tx 0, đụng "F" với Tx 3!

  Diễn biến thuật toán tham lam (`schedule_parallel`):
    • Lô 0:
        - Xét Tx 0 [A, B] → nhận! `touched = {A, B}`
        - Xét Tx 1 [C, D] → không đụng `{A, B}` → nhận! `touched = {A, B, C, D}`
        - Xét Tx 2 [B, E] → đụng `B` → BỎ QUA (đợi lô sau)
        - Xét Tx 3 [F, G] → không đụng `{A, B, C, D}` → nhận! `touched = {A, B, C, D, F, G}`
        - Xét Tx 4 [A, F] → đụng `A` và `F` → BỎ QUA
      ► Kết quả Lô 0: [Tx 0, Tx 1, Tx 3] chạy ĐỒNG THỜI trên 3 luồng CPU!
    • Lô 1:
        - Xét Tx 2 [B, E] → nhận! `touched = {B, E}`
        - Xét Tx 4 [A, F] → không đụng `{B, E}` → nhận! `touched = {B, E, A, F}`
      ► Kết quả Lô 1: [Tx 2, Tx 4] chạy ĐỒNG THỜI trên 2 luồng CPU!

  SO SÁNH THÔNG LƯỢNG:
    • CosmWasm / EVM (không biết trước khóa chạm tới): bắt buộc chạy 5 bước tuần tự!
    • Solana Sealevel (khai báo trước tài khoản): chỉ mất 2 lô song song!
```

Tuy nhiên, kiến trúc khai báo trước của Solana cũng bộc lộ một nút thắt cổ chai thực tế mà mọi kỹ sư thiết kế giao thức phải né tránh: **Xung đột Tài khoản Nóng (*Hot-Account Contention*)**. Nếu 10.000 người dùng cùng gửi giao dịch hoán đổi (swap) trong một giây mà mọi giao dịch đều ghi vào **cùng một tài khoản `GlobalConfig`** hoặc cùng một tài khoản kho thanh khoản duy nhất, thì `schedule_parallel` sẽ đẩy toàn bộ 10.000 giao dịch vào `10.000` lô riêng lẻ — đánh mất hoàn toàn lợi thế đa luồng và khiến phí ưu tiên tăng vọt! Đó là lý do các giao thức Solana hiệu năng cao (như sổ lệnh hoặc AMM phân mảnh) luôn tách trạng thái người dùng ra các **PDA riêng theo từng người dùng**, chỉ đọc (không ghi) vào tài khoản cấu hình khi giao dịch, và thiết kế nhiều nhóm thanh khoản song song thay vì dồn hết vào một tài khoản ghi duy nhất.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm tra ba góc cạnh sâu hơn của lập lịch Sealevel và thiết kế PDA song song:

1. Giả sử một giao thức NFT trên Solana thiết kế một tài khoản đếm toàn cục `GlobalMintCounter` (`is_writable = true`) để gán số thứ tự `1, 2, 3, ...` mỗi khi bất kỳ người dùng nào trên thế giới đúc NFT mới. Điều gì xảy ra với `batch_count` trong `schedule_parallel` khi `1.000` người dùng đúc NFT trong cùng một khối, và làm thế nào để giữ thông lượng song song mà mỗi người vẫn có số đếm riêng?
2. Quan sát hàm `schedule_parallel` trong `code/ch72/src/main.rs`: hàm này đang coi mọi tài khoản liệt kê trong `Vec<Address>` đều là ghi (`Write`). Nếu có 3 giao dịch chỉ **đọc** (`is_writable = false`) cùng một tài khoản `"OraclePyth"`, một giao dịch **ghi** vào `"OraclePyth"`, và cả 4 không chạm tài khoản nào khác, số lô tối thiểu thực tế trên Sealevel (khi phân biệt Đọc/Ghi) là bao nhiêu?
3. Thuật toán tham lam trong `schedule_parallel` luôn xếp các giao dịch theo thứ tự xuất hiện `0..N` vào lô đầu tiên không xung đột. Trên đồ thị xung đột 4 đỉnh dạng đường thẳng (`Tx0-[A]-Tx1-[B]-Tx2-[C]-Tx3`), thuật toán tham lam chia làm mấy lô, và liệu thứ tự đầu vào có thể làm thuật toán tham lam cần nhiều lô hơn số sắc tố đồ thị (*chromatic number*) tối ưu không?

- **Phân tích**:
  1. Vì tất cả `1.000` giao dịch đều đánh dấu ghi vào cùng một địa chỉ `GlobalMintCounter`, điều kiện `account.iter().any(|a| touched.contains(&a))` sẽ đúng với mọi cặp giao dịch — khiến `batch_count` tăng vọt lên đúng `1.000` lô (suy biến thành thực thi tuần tự 100% hệt như chuỗi đơn luồng!). Để khôi phục tính song song, các thiết kế chuẩn trên Solana thay thế bộ đếm tuần tự toàn cục bằng **PDA riêng cho từng người dùng hoặc từng NFT** dẫn xuất từ `(b"mint", user_pubkey, mint_pubkey)` (như `CounterProgram::counter_address(owner)` trong `ch72`), giúp 1.000 giao dịch chạm 1.000 tài khoản PDA hoàn toàn rời nhau và chạy gọn trong `1` lô duy nhất!
  2. Số lô tối thiểu là **`2` lô**: Lô 1 gom tất cả 3 giao dịch chỉ đọc `"OraclePyth"` chạy song song cùng lúc (theo đúng quy tắc *Reader–Reader* của `RwLock`), và Lô 2 chạy riêng giao dịch ghi `"OraclePyth"` (hoặc chạy giao dịch ghi ở Lô 1 rồi 3 giao dịch đọc ở Lô 2). Lưu ý quan trọng là dù có `1.000` giao dịch chỉ đọc cùng một Oracle, chúng vẫn không xung đột với nhau! (Bạn sẽ trực tiếp mở rộng `schedule_parallel` thành bộ lập lịch phân biệt Đọc/Ghi `schedule_rw_parallel` ở Bài tập 3).
  3. Trên đồ thị đường thẳng `Tx0—Tx1—Tx2—Tx3`: thuật toán tham lam duyệt từ 0 tới 3: Lô 0 nhận `Tx0` (bỏ `Tx1`), nhận `Tx2` (bỏ `Tx3`) $\rightarrow$ `[0, 2]`; Lô 1 nhận `[1, 3]` $\rightarrow$ đạt đúng `2` lô tối ưu (đồ thị hai phía *bipartite*). Tuy nhiên, nói chung bài toán tô màu đồ thị tối ưu (*graph coloring*) là NP-hard; nếu đổi thứ tự trên một đồ thị 4 đỉnh dạng vương miện hoặc chuỗi 6 đỉnh được sắp xếp khéo léo (`Tx0` và `Tx3` không kề nhau ở hai đầu đối diện, v.v.), thứ tự tham lam cố định có thể dùng `3` lô trong khi lịch trình tối ưu chỉ cần `2` lô. Bộ lập lịch thực tế chấp nhận thuật toán tham lam chi phí tuyến tính gần đúng vì việc tìm lịch tối ưu toàn cục tốn quá nhiều thời gian trước ngưỡng 400 ms/slot của Solana!

</details>

---

### 5. Đối chiếu Liên Ngôn ngữ (`C/C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực Effective Rust

Vì sao cả hai hệ sinh thái không-EVM lớn nhất đều hội tụ về **Rust** làm ngôn ngữ viết hợp đồng thông minh (ngay cả khi bản thân tầng đồng thuận Cosmos SDK lại được viết bằng Go!)? Bảng đối chiếu bốn ngôn ngữ dưới đây phơi bày lý do kỹ thuật ở cấp máy ảo (Wasm / SBF), trình dọn rác và an toàn số học:

| Tiêu chí kỹ thuật | `C / C++` (EOSIO C++ / libsecp) | `Python` (Vyper / PyTeal) | `Go` (Cosmos SDK / Geth) | `Rust 2024` (CosmWasm / Solana) |
|---|---|---|---|---|
| **Tính tất định & Trình dọn rác (GC) trong VM** | Không có GC, nhị phân Wasm/eBPF nhỏ gọn, tốc độ tối đa; nhưng lập trình viên tự quản con trỏ. | Máy ảo CPython không chạy trực tiếp on-chain; chỉ dùng DSL biên dịch sang bytecode EVM/TEAL riêng, thiếu biểu đạt hệ thống. | Có trình dọn rác (GC) và Goroutine runtime nặng hàng MB: **không phù hợp** làm nhị phân Wasm/SBF gọn nhẹ đo đếm gas từng lệnh một cách tất định. *(Cosmos dùng Go cho tầng nút mạng, nhưng chọn Rust cho Wasm smart contract!)* | **Không GC, nhị phân Wasm/SBF siêu gọn**, chi phí cấp phát và giải phóng bộ nhớ hoàn toàn tất định ở thời gian biên dịch $\rightarrow$ khớp hoàn hảo cơ chế đo gas/Compute Unit. |
| **An toàn tràn số học tài sản (`Money`)** | Tràn số có dấu (`int64_t`) là **Hành vi Không xác định (UB)**; tràn không dấu bọc vòng âm thầm nếu quên kiểm tra $\rightarrow$ lỗ hổng đúc tiền ảo kinh điển. | `int` độ dài vô hạn trong Python gốc, nhưng trên Vyper/EVM bị kẹp `uint256` và tốn gas khi ép kiểm tra. | Tràn số nguyên bọc vòng im lặng (`uint64` + 1 = 0) mà không có cơ chế cảnh báo ngôn ngữ mặc định; dễ sót kiểm tra khi cộng trừ số dư. | `u128` bản địa đủ lớn cho 18 chữ số thập phân; chế độ debug bật panic tràn số, cùng API tường minh `checked_add`/`checked_sub`/`saturating_sub` chuyển lỗi thành `ContractError`. |
| **Cách ly quyền Đọc vs Ghi ở thời gian biên dịch** | Con trỏ `const` có thể bị ép kiểu bỏ `const_cast`; không có khái niệm mượn độc quyền tĩnh chống aliasing. | Kiểm tra trang trí `@view` ở tầng trình biên dịch DSL riêng (Vyper), không phải năng lực của ngôn ngữ Python tổng quát. | Không phân biệt con trỏ chỉ đọc với con trỏ khả biến (`*Store` truyền vào vẫn sửa ngầm được mọi trường). | **`Deps` vs `DepsMut`** tách rời tĩnh tại biên dịch (`E0308`); quy tắc **Aliasing XOR Mutability** (`split_at_mut`, `E0499`, `E0502`) chặn ghi đè chồng chéo ngay trong `rustc`. |
| **An toàn con trỏ & Bố cục bộ nhớ rời** | Nhầm ranh giới mảng byte `account->data` gây tràn bộ đệm hoặc *Use-After-Free* ngay trong hộp cát hợp đồng. | Không cho thao tác con trỏ thô; an toàn nhưng mất khả năng đọc-ghi không sao chép trực tiếp lên buffer. | Kiểm tra ranh giới slice lúc chạy, nhưng dễ quên khóa hoặc chia sẻ con trỏ giữa các cấu trúc gây sai lệch ngầm. | Mọi thao tác trên `account.data: Vec<u8>` đều có kiểm tra ranh giới an toàn và tách lát cắt không cấp phát qua `split_at_mut`, `try_into()`. |
| **Xử lý lỗi & Máy trạng thái giao thức** | Mã lỗi số nguyên `int` dễ bị bỏ qua; thiếu `match` vét cạn khi thêm trạng thái mới vào `Escrow`. | Ngoại lệ động hoặc `assert` runtime; dễ bỏ sót nhánh kiểm tra khi nâng cấp quy trình. | Trả cặp `(val, err)` nhưng không bắt buộc xử lý tất cả nhánh `enum`; dễ quên nhánh `switch`. | **`#[must_use]` trên `Result<Response, ContractError>`** và **`match` vét cạn** trên `EscrowState` / `TokenMsg` / `SolanaError`: thiếu một nhánh là `rustc` từ chối biên dịch! |

#### Chuẩn mực Effective Rust cho Hợp đồng Thông minh (`❌` vs `✅`)

1. **Giữ tham chiếu đọc `store.get(...)` xuyên qua lệnh ghi `store.set(...)`**:
   - ❌ **Đối mẫu**: Giữ `let raw = store.get(key);` (`Option<&Vec<u8>>`) rồi gọi ngay `store.set(key, ...)` khi `raw` vẫn còn dùng ở dòng sau $\rightarrow$ kích hoạt lỗi `E0502` vì vi phạm nguyên tắc vay mượn.
   - ✅ **Chuẩn mực**: Giải mã ngay ra kiểu giá trị `Copy` nhỏ gọn (như `Store::balance` giải mã `u128::from_be_bytes`) để giải phóng lượt mượn `&Store` trước khi thực hiện bất kỳ thao tác ghi `&mut Store` nào.
2. **Trừ hoặc cộng số dư bằng toán tử `-` / `+` trần**:
   - ❌ **Đối mẫu**: Viết `let new_bal = avail - amount;` hoặc `recipient_bal + amount;` trên số dư tài sản. Trong bản dựng `--release` (như bytecode Wasm/SBF khi tắt `overflow-checks = true`!), phép toán vượt ngưỡng có thể **bọc vòng âm thầm** biến số dư 0 thành `u128::MAX`!
   - ✅ **Chuẩn mực**: Luôn kiểm tra tràn số tường minh bằng `checked_sub` / `checked_add` (hoặc kiểm tra điều kiện `<` trước khi trừ như `sub_balance` và `add_balance` trong `TokenCw20`), chuyển kết quả `None` sang lỗi miền `ContractError::InsufficientFunds` / `ContractError::Overflow`. (Ngoài ra, trong tệp `Cargo.toml` của hợp đồng Wasm/Solana thật, luôn bật `overflow-checks = true` cho cả hồ sơ `[profile.release]`).
3. **Cập nhật hạn mức `allowance` trước khi kiểm tra đủ số dư trong `TransferFrom`**:
   - ❌ **Đối mẫu**: Trừ hạn mức `allowance` trước rồi mới gọi `sub_balance(owner)` và `add_balance(recipient)`: nếu bước chuyển thất bại ở mô hình không tự rollback (hoặc `SubMsg` bắt lỗi), người được ủy quyền bị mất oan hạn mức.
   - ✅ **Chuẩn mực**: Áp dụng nghiêm ngặt trình tự **Checks – Effects – Interactions**: kiểm tra toàn bộ điều kiện (hạn mức, khác 0, số dư khả dụng, không tràn người nhận) **trước** khi ghi bất kỳ khóa nào vào `Store`, và chỉ phát `Response.messages` ra ngoài ở bước cuối cùng.
4. **Chỉ kiểm tra `is_signer` và `owner` trên Solana mà bỏ qua PDA / `Discriminator`**:
   - ❌ **Đối mẫu**: Viết đủ `must_be_signer` và `must_be_owned_by` rồi yên tâm đọc `counter.data`. Kẻ tấn công vẫn đưa được **tài khoản hợp lệ của người khác** (cùng `program_id`) hoặc đưa nhầm kiểu tài khoản cùng kích thước vào để thao túng!
   - ✅ **Chuẩn mực**: Kiểm tra trọn bộ: `is_signer` + `is_writable` + `owner == program_id` + **tái tính địa chỉ PDA bằng Canonical Bump** (kèm dấu phân cách hạt giống) + kiểm tra **byte định danh kiểu (*Discriminator*)** ở đầu mảng `data`. Trong sản xuất, dùng macro khai báo của Anchor để trình biên dịch sinh tự động.
5. **Mượn khả biến đồng thời hai phần tử trong cùng lát cắt `&mut [Account]`**:
   - ❌ **Đối mẫu**: Viết `transfer(&mut accounts[0], &mut accounts[1], 30)` khiến `rustc` báo lỗi `E0499` (hai lượt mượn `&mut` trên cùng lát cắt `accounts`), hoặc trong Solana thật gọi `try_borrow_mut_data()` hai lần mà không mở/đóng khối phạm vi gây lỗi runtime `AccountBorrowFailed`.
   - ✅ **Chuẩn mực**: Dùng `let (a, b) = accounts.split_at_mut(1);` để chia lát cắt thành hai nửa rời nhau không tốn bộ nhớ Heap, hoặc tách rõ phạm vi mượn bằng cặp ngoặc `{ ... }` trước khi chuyển sang tài khoản kế tiếp.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc dồn hơn bảy trăm dòng mã thực thi cùng một lúc, năm thí nghiệm độc lập, tự biên dịch được dưới đây tách rời từng cơ chế cốt lõi để bạn tự chạy, thử bẻ gãy từng bất biến bảo mật và quan sát kết quả tức thì. Toàn bộ kiến trúc hợp nhất với đầy đủ `32` bài kiểm thử nằm trong tệp crate [code/ch72/src/main.rs](./code/ch72/src/main.rs).

### Thí nghiệm 1: Kho Khóa–Giá trị `Store` & Rào chắn Kiểu `Deps` vs `DepsMut`

Thí nghiệm đầu tiên dựng kho `Store` dùng `BTreeMap<Vec<u8>, Vec<u8>>` tuần tự hóa `u128` dạng big-endian và mô phỏng hai kiểu bọc `Deps<'a>(&'a Store)` với `DepsMut<'a>(&'a mut Store)` — chứng minh rằng một hàm nhận `Deps` chỉ có thể đọc số dư chứ tuyệt đối không gọi được phương thức sửa kho, đồng thời có thể hạ quyền từ `DepsMut` qua `.as_ref()`.

```rust
use std::collections::BTreeMap;

#[derive(Default)]
struct Store {
    kv: BTreeMap<Vec<u8>, Vec<u8>>,
}

impl Store {
    fn set_balance(&mut self, addr: &str, v: u128) {
        self.kv.insert(format!("balance:{addr}").into_bytes(), v.to_be_bytes().to_vec());
    }
    fn balance(&self, addr: &str) -> u128 {
        self.kv
            .get(format!("balance:{addr}").as_bytes())
            .and_then(|b| b.get(..16))
            .map(|s| u128::from_be_bytes(s.try_into().unwrap()))
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy)]
struct Deps<'a> { storage: &'a Store }
struct DepsMut<'a> { storage: &'a mut Store }

impl<'a> DepsMut<'a> {
    fn as_ref(&self) -> Deps<'_> { Deps { storage: self.storage } }
}

fn query_balance(deps: Deps<'_>, addr: &str) -> u128 {
    // Không thể gọi `deps.storage.set_balance(...)` ở đây: `storage` là `&Store`!
    deps.storage.balance(addr)
}

fn execute_mint(deps: DepsMut<'_>, to: &str, amount: u128) -> u128 {
    let cur = query_balance(deps.as_ref(), to); // Hạ quyền `DepsMut` -> `Deps`
    let next = cur.checked_add(amount).expect("tràn số");
    deps.storage.set_balance(to, next);
    next
}

fn main() {
    let mut store = Store::default();
    let deps_mut = DepsMut { storage: &mut store };
    assert_eq!(query_balance(deps_mut.as_ref(), "An"), 0);
    let after = execute_mint(deps_mut, "An", 500_000);
    assert_eq!(after, 500_000);
    assert_eq!(query_balance(Deps { storage: &store }, "An"), 500_000);
    println!("Thí nghiệm 1 OK: `Deps` chỉ đọc, `DepsMut` ghi và hạ quyền qua `as_ref()`.");
}
```

### Thí nghiệm 2: Token CW20 & Kỷ luật Checks–Effects–Interactions trong `TransferFrom`

Thí nghiệm thứ hai cô lập dòng chảy `Approve` và `TransferFrom` trên kho `Store`, kiểm chứng hai bất biến tài chính quan trọng: tổng cung không đổi sau khi chuyển khoản, và một lệnh `TransferFrom` thất bại vì chủ sở hữu thiếu số dư **tuyệt đối không làm hao hụt hạn mức `allowance`** đã cấp cho sàn giao dịch.

```rust
use std::collections::BTreeMap;

#[derive(Default)]
struct Store(BTreeMap<String, u128>);

#[derive(Debug, PartialEq)]
enum Error { ZeroAmount, InsufficientFunds, InsufficientAllowance, Overflow }

fn transfer_from(
    store: &mut Store,
    caller: &str,
    owner: &str,
    recipient: &str,
    qty: u128,
) -> Result<(), Error> {
    if qty == 0 { return Err(Error::ZeroAmount); }
    let allow_key = format!("allow:{owner}:{caller}");
    let limit = *store.0.get(&allow_key).unwrap_or(&0);
    if limit < qty { return Err(Error::InsufficientAllowance); }

    let bal_owner = *store.0.get(owner).unwrap_or(&0);
    if bal_owner < qty { return Err(Error::InsufficientFunds); }

    let bal_rcpt = *store.0.get(recipient).unwrap_or(&0);
    let new_rcpt = bal_rcpt.checked_add(qty).ok_or(Error::Overflow)?;

    // TÁC ĐỘNG chỉ xảy ra SAU KHI toàn bộ bước kiểm tra đã thông qua:
    store.0.insert(owner.into(), bal_owner - qty);
    store.0.insert(recipient.into(), new_rcpt);
    store.0.insert(allow_key, limit - qty);
    Ok(())
}

fn main() {
    let mut s = Store::default();
    s.0.insert("An".into(), 1_000);
    s.0.insert("allow:An:San".into(), 5_000); // Hạn mức 5000 nhưng An chỉ có 1000

    assert_eq!(transfer_from(&mut s, "San", "An", "Binh", 2_000), Err(Error::InsufficientFunds));
    assert_eq!(s.0["allow:An:San"], 5_000, "thất bại không được trừ oan hạn mức");

    transfer_from(&mut s, "San", "An", "Binh", 600).unwrap();
    assert_eq!((s.0["An"], s.0["Binh"], s.0["allow:An:San"]), (400, 600, 4_400));
    println!("Thí nghiệm 2 OK: CEI bảo vệ hạn mức nguyên vẹn khi chuyển thất bại.");
}
```

### Thí nghiệm 3: Máy Trạng thái Ký quỹ `Escrow` & Mô hình Actor `Response`

Thí nghiệm thứ ba cài đặt hợp đồng ký quỹ 3 bên (`buyer`, `seller`, `arbiter`) gắn đồng hồ khối `Env` và cơ chế trả thông điệp bất đồng bộ `Response.messages`. Hãy chú ý cách `EscrowState` khóa chặt quá trình chuyển trạng thái một chiều (`Holding` $\rightarrow$ `Released` hoặc `Refunded`) để chặn rút tiền hai lần (`AlreadySettled`), chặn người bán tự giải ngân cho chính mình (`Forbidden`), và chặn hoàn tiền trước hạn (`BeforeDeadline`).

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State { Holding, Released, Refunded }

#[derive(Debug, PartialEq)]
enum ErrEscrow { ZeroFunds, AlreadySettled, Forbidden, BeforeDeadline(u64) }

struct Escrow {
    buyer: String,
    seller: String,
    arbiter: String,
    amount: u128,
    deadline: u64,
    state: State,
}

impl Escrow {
    fn new(sender: &str, funds: u128, seller: &str, arbiter: &str, deadline: u64) -> Result<Self, ErrEscrow> {
        if funds == 0 { return Err(ErrEscrow::ZeroFunds); }
        Ok(Self { buyer: sender.into(), seller: seller.into(), arbiter: arbiter.into(), amount: funds, deadline, state: State::Holding })
    }
    fn release(&mut self, sender: &str) -> Result<String, ErrEscrow> {
        if self.state != State::Holding { return Err(ErrEscrow::AlreadySettled); }
        if sender != self.buyer && sender != self.arbiter { return Err(ErrEscrow::Forbidden); }
        self.state = State::Released; // Chốt trạng thái TRƯỚC khi trả thông điệp Actor ra ngoài
        Ok(format!("BankMsg::Send {{ to: {}, amount: {} }}", self.seller, self.amount))
    }
    fn refund(&mut self, sender: &str, now: u64) -> Result<String, ErrEscrow> {
        if self.state != State::Holding { return Err(ErrEscrow::AlreadySettled); }
        if sender != self.arbiter {
            if sender != self.buyer { return Err(ErrEscrow::Forbidden); }
            if now < self.deadline { return Err(ErrEscrow::BeforeDeadline(self.deadline - now)); }
        }
        self.state = State::Refunded;
        Ok(format!("BankMsg::Send {{ to: {}, amount: {} }}", self.buyer, self.amount))
    }
}

fn main() {
    let mut e = Escrow::new("Buyer", 500, "Seller", "Arbiter", 2000).unwrap();
    assert_eq!(e.release("Seller"), Err(ErrEscrow::Forbidden));
    assert_eq!(e.refund("Buyer", 1500), Err(ErrEscrow::BeforeDeadline(500)));
    let msg = e.release("Buyer").unwrap();
    assert_eq!(e.state, State::Released);
    assert_eq!(e.release("Arbiter"), Err(ErrEscrow::AlreadySettled));
    assert_eq!(e.refund("Arbiter", 3000), Err(ErrEscrow::AlreadySettled));
    println!("Thí nghiệm 3 OK: phát thông điệp Actor `{msg}` và chặn rút hai lần.");
}
```

### Thí nghiệm 4: Tài khoản Solana, PDA Chống Va chạm Hạt giống & Bốn Lớp Kiểm tra

Thí nghiệm thứ tư tái hiện mô hình tài khoản rời của Solana: hàm `derive_pda` sử dụng dấu phân cách `0xFF` giữa các lát cắt hạt giống (chứng minh `["ab", "c"]` không bao giờ trùng `["a", "bc"]`), và `increment` thực thi tuần tự 4 phép kiểm bắt buộc (`is_signer`, `is_writable`, `owner`, `PDA`) để bẫy mọi chiêu trò tấn công kinh điển.

```rust
#[derive(Clone)]
struct Account {
    address: String,
    owner: String,
    data: Vec<u8>,
    is_signer: bool,
    is_writable: bool,
}

#[derive(Debug, PartialEq)]
enum SolErr { MissingSig, ReadOnly, WrongOwner, WrongPda }

const PROG_ID: &str = "Counter111";

fn derive_pda(seeds: &[&[u8]], prog: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for part in seeds {
        for &b in *part { h = (h ^ b as u64).wrapping_mul(0x100000001b3); }
        h = (h ^ 0xFF).wrapping_mul(0x100000001b3); // Ranh giới hạt giống bắt buộc
    }
    for &b in prog.as_bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3); }
    format!("PDA{h:016x}")
}

fn increment(accounts: &mut [Account]) -> Result<u64, SolErr> {
    let owner_addr = {
        let user = &accounts[0];
        if !user.is_signer { return Err(SolErr::MissingSig); }
        user.address.clone()
    };
    let counter = &mut accounts[1];
    if !counter.is_writable { return Err(SolErr::ReadOnly); }
    if counter.owner != PROG_ID { return Err(SolErr::WrongOwner); }
    if counter.address != derive_pda(&[b"counter", owner_addr.as_bytes()], PROG_ID) {
        return Err(SolErr::WrongPda);
    }
    let val = u64::from_le_bytes(counter.data[..8].try_into().unwrap()) + 1;
    counter.data[..8].copy_from_slice(&val.to_le_bytes());
    Ok(val)
}

fn main() {
    assert_ne!(derive_pda(&[b"ab", b"c"], PROG_ID), derive_pda(&[b"a", b"bc"], PROG_ID));
    let mut accs = vec![
        Account { address: "An".into(), owner: "sys".into(), data: vec![], is_signer: true, is_writable: false },
        Account { address: derive_pda(&[b"counter", b"An"], PROG_ID), owner: PROG_ID.into(), data: vec![0; 8], is_signer: false, is_writable: true },
    ];
    assert_eq!(increment(&mut accs), Ok(1));

    // Kẻ tấn công An đưa PDA hợp lệ của Bình vào `accs[1]`: chỉ lớp kiểm PDA mới bắt được!
    let mut stolen = accs.clone();
    stolen[1].address = derive_pda(&[b"counter", b"Binh"], PROG_ID);
    assert_eq!(increment(&mut stolen), Err(SolErr::WrongPda));
    println!("Thí nghiệm 4 OK: PDA phân cách hạt giống và 4 lớp kiểm chặn tráo két người khác.");
}
```

### Thí nghiệm 5: Lập lịch Song song Sealevel & Chia lát cắt Không Trùng Lặp (`split_at_mut`)

Thí nghiệm cuối cùng kết nối hai mặt của năng lực xử lý dữ liệu trên Solana: ở tầng mạng, `schedule_parallel` chứng minh cách gom các giao dịch rời nhau vào ít lô thực thi đồng thời hơn hẳn thực thi tuần tự (đồng thời minh họa suy biến `batch_count == N` khi chạm tài khoản nóng `"HotPool"`); còn ở tầng hàm, `split_at_mut(1)` minh họa cách Rust cấp quyền `&mut` cho hai tài khoản trong cùng lát cắt `&mut [Account]` mà không sao chép dữ liệu trên Heap.

```rust
fn schedule_parallel(txs: &[Vec<&str>]) -> Vec<Vec<usize>> {
    let mut batches = Vec::new();
    let mut done = vec![false; txs.len()];
    let mut left = txs.len();
    while left > 0 {
        let mut batch = Vec::new();
        let mut locked: Vec<&str> = Vec::new();
        for (i, accs) in txs.iter().enumerate() {
            if done[i] || accs.iter().any(|a| locked.contains(a)) { continue; }
            batch.push(i);
            locked.extend(accs.iter().copied());
            done[i] = true;
            left -= 1;
        }
        batches.push(batch);
    }
    batches
}

fn transfer_lamports_slice(accounts: &mut [u64], v: u64) -> Result<(), &'static str> {
    let (src_slice, dst_slice) = accounts.split_at_mut(1);
    if src_slice[0] < v { return Err("không đủ lamports"); }
    src_slice[0] -= v;
    dst_slice[0] += v;
    Ok(())
}

fn main() {
    let disjoint_txs = vec![vec!["A", "B"], vec!["C", "D"], vec!["B", "E"], vec!["F", "G"], vec!["A", "F"]];
    let batches = schedule_parallel(&disjoint_txs);
    assert_eq!(batches, vec![vec![0, 1, 3], vec![2, 4]]);

    let hot_txs = vec![vec!["HotPool", "U1"], vec!["HotPool", "U2"], vec!["HotPool", "U3"]];
    assert_eq!(schedule_parallel(&hot_txs).len(), 3, "đụng tài khoản nóng → tuần tự hóa 100%");

    let mut lamports = [100u64, 50u64];
    transfer_lamports_slice(&mut lamports, 30).unwrap();
    assert_eq!(lamports, [70, 80]);
    println!("Thí nghiệm 5 OK: gom 5 tx thành {} lô song song và chuyển lamports via split_at_mut.", batches.len());
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch72/src/main.rs](./code/ch72/src/main.rs))**: Hợp nhất trọn vẹn hai kiến trúc CosmWasm và Solana trong một crate thuần `std` (`0` phụ thuộc ngoài, không cảnh báo biên dịch) với **32 bài kiểm thử đơn vị tất định**. Chạy kiểm chứng trực tiếp bằng `rustc --edition 2024 --test -D warnings -o /tmp/wf_ch72 code/ch72/src/main.rs && /tmp/wf_ch72 && rm -f /tmp/wf_ch72` (hoặc qua workspace `cargo run -p ch72` và `cargo test -p ch72`).

### Giải phẫu Kiến trúc Crate `ch72` & Bất biến Kỹ thuật

Crate [code/ch72/src/main.rs](./code/ch72/src/main.rs) chia làm ba phần rạch ròi theo tiến trình bài học:

1. **Phần I — Mô hình CosmWasm (`Env`, `MessageInfo`, `Store`, `ContractError`, `Event`, `Response`, `TokenMsg`, `TokenCw20`, `EscrowState`, `Escrow`)**:
   - `Store` dùng `BTreeMap<Vec<u8>, Vec<u8>>` bảo đảm tính tất định khi quét và giải mã `u128` theo chuẩn big-endian (`to_be_bytes` / `from_be_bytes`).
   - `TokenCw20` cài đủ `create`, `Transfer`, `Burn`, `Approve`, `TransferFrom` cùng kiểm tra `ZeroAmount`, `InsufficientFunds` và `Overflow` (`checked_add`), giữ nguyên thứ tự kiểm tra hết trước khi trừ `allowance`.
   - `Escrow` dựng máy trạng thái `Holding -> Released | Refunded`, chỉ cho phép `buyer` hoặc `arbiter` giải ngân, khóa `refund` của `buyer` trước `deadline` (`BeforeDeadline`), và phát `Response.messages` thay vì gọi đồng bộ.
2. **Phần II — Mô hình Solana (`Account`, `SolanaError`, `derive_pda`, `CheckAccount`, `CounterProgram`)**:
   - `derive_pda` băm tuần tự từng lát cắt hạt giống kèm dấu phân cách `0xFF` trước khi trộn `program_id`.
   - `CheckAccount` tách riêng bốn phép kiểm độc lập (`must_be_signer`, `must_be_owned_by`, `must_be_writable`, `must_be_valid_pda`) để `CounterProgram::increment` bắt từng lỗi từ `MissingSignature` đến `WrongPda`.
   - `CounterProgram::transfer_lamports` bảo toàn tổng `lamports` và tránh tràn âm bằng kiểm tra `owner.lamports < v`.
3. **Phần III — So sánh thông lượng (`ParallelAnalysis`, `schedule_parallel`)**:
   - Lập lịch tham lam chứng minh giao dịch khai báo tài khoản rời nhau được gom cùng lô chạy song song (`[[0, 1, 3], [2, 4]]` thay vì `5` bước tuần tự), đồng thời làm nền cho bộ lập lịch phân biệt Đọc/Ghi ở Bài tập 3.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (Compiler Error Guide)

Khi viết hợp đồng thông minh CosmWasm và chương trình Solana bằng Rust 2024, bạn sẽ liên tục bắt gặp năm lỗi biên dịch kinh điển của `rustc` (cùng một lỗi mượn động lúc chạy trên Solana) — mỗi lỗi tương ứng với một quy tắc an toàn bộ nhớ hoặc phân tách quyền hạn trong kiến trúc hợp đồng:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Runtime | Nguyên nhân trong mã Hợp đồng Thông minh | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0502** | ``cannot borrow `*store` as mutable because it is also borrowed as immutable`` | Giữ tham chiếu `store.get(key)` (`Option<&Vec<u8>>`) còn sống khi gọi `store.set(key, ...)` ở dòng kế tiếp. | Đọc và giải mã xong giá trị `u128` (`Copy`) qua `Store::balance` rồi mới gọi `store.set(...)`. |
| **E0499** | ``cannot borrow `accounts[_]` as mutable more than once at a time`` | Truyền đồng thời `&mut accounts[0]` và `&mut accounts[1]` từ một lát cắt `&mut [Account]` vào `transfer_lamports`. | Dùng `let (a, b) = accounts.split_at_mut(1);` để tách thành hai lát cắt khả biến rời nhau. |
| **E0308** | ``mismatched types — expected `Deps<'_>`, found `DepsMut<'_>` `` | Truyền thẳng `deps: DepsMut` vào hàm chỉ đọc yêu cầu `Deps` (hệ thống kiểu bảo vệ ranh giới `query` vs `execute`). | Gọi `deps.as_ref()` (hoặc `self.storage` khi reborrow) để hạ quyền khả biến xuống chỉ đọc. |
| **E0277** | `` `?` couldn't convert the error to `ContractError` `` | Dùng toán tử `?` trả về lỗi `StdError` / `SolanaError` bên trong hàm trả `Result<_, ContractError>`. | Cài đặt `impl From<StdError> for ContractError` (hoặc dùng `#[from]` của `thiserror` trong SDK thật). |
| **E0596** | ``cannot borrow `escrow` as mutable, as it is not declared as mutable`` | Gọi `escrow.release(&info)` hoặc `store.set(...)` lên biến khởi tạo không có từ khóa `mut`. | Khai báo `let mut escrow = ...` tại nơi khởi tạo khi còn cần thay đổi trạng thái. |
| **`AccountBorrowFailed` (Runtime Solana)** | Lỗi từ `RefCell::try_borrow_mut_data()` khi chạy trên chuỗi | Truyền trùng một tài khoản hai lần và mượn `try_borrow_mut_data()` ở biến thứ hai trước khi thả `RefMut` thứ nhất. | Kiểm tra trùng khóa công khai và đặt mỗi lần mượn vào một khối ngoặc `{ ... }` riêng để giải phóng sớm. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa lỗi đầu tiên tái hiện trực tiếp cặp lỗi mượn chồng chéo kinh điển trong kho `Store` (`E0502`) và trong lát cắt tài khoản Solana (`E0499`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::BTreeMap;

struct Store { kv: BTreeMap<Vec<u8>, Vec<u8>> }
impl Store {
    fn get(&self, key: &[u8]) -> Option<&Vec<u8>> { self.kv.get(key) }
    fn set(&mut self, key: &[u8], val: &[u8]) { self.kv.insert(key.to_vec(), val.to_vec()); }
}

struct Account { lamports: u64 }
fn transfer_lamports(from: &mut Account, to: &mut Account, amount: u64) {
    from.lamports -= amount;
    to.lamports += amount;
}

fn demo_borrow_conflict(store: &mut Store) {
    let prev = store.get(b"balance:An");
    store.set(b"balance:An", b"100");
    let _ = prev;
}

fn demo_double_mut_slice(accounts: &mut [Account]) {
    transfer_lamports(&mut accounts[0], &mut accounts[1], 10);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `*store` as mutable because it is also borrowed as immutable
  --> /tmp/diag_ch72_a.rs:27:5
   |
26 |     let prev = store.get(b"balance:An");
   |                ----- immutable borrow occurs here
27 |     store.set(b"balance:An", b"100");
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
28 |     let _ = prev;
   |             ---- immutable borrow later used here

error[E0499]: cannot borrow `accounts[_]` as mutable more than once at a time
  --> /tmp/diag_ch72_a.rs:32:41
   |
32 |     transfer_lamports(&mut accounts[0], &mut accounts[1], 10);
   |     ----------------- ----------------  ^^^^^^^^^^^^^^^^ second mutable borrow occurs here
   |     |                 |
   |     |                 first mutable borrow occurs here
   |     first borrow later used by call
   |
   = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices
```

Nhóm lỗi thứ hai minh họa ranh giới kiểu `Deps` vs `DepsMut` (`E0308`), thiếu `From` khi lan truyền lỗi với `?` (`E0277`), và quên `mut` trên biến trạng thái hợp đồng (`E0596`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (nhóm lỗi Type Boundary, Error Conversion & Mutability):
struct Deps<'a>(&'a [u8]);
struct DepsMut<'a>(&'a mut [u8]);

fn query_balance(deps: Deps<'_>) -> usize { deps.0.len() }
fn execute_with_query(deps: DepsMut<'_>) -> usize { query_balance(deps) }

#[derive(Debug)]
enum StdError { InvalidUtf8 }
#[derive(Debug)]
enum ContractError { ZeroAmount }

fn parse_key() -> Result<(), StdError> { Err(StdError::InvalidUtf8) }
fn handle_execute() -> Result<(), ContractError> {
    parse_key()?;
    Err(ContractError::ZeroAmount)
}

struct Escrow { settled: bool }
impl Escrow { fn release(&mut self) { self.settled = true; } }

fn main() {
    let escrow = Escrow { settled: false };
    escrow.release();
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0308]: mismatched types
 --> /tmp/diag_ch72_b.rs:9:19
  |
9 |     query_balance(deps)
  |     ------------- ^^^^ expected `Deps<'_>`, found `DepsMut<'_>`
  |     |
  |     arguments to this function are incorrect
  |
note: function defined here
 --> /tmp/diag_ch72_b.rs:4:4
  |
4 | fn query_balance(deps: Deps<'_>) -> usize {
  |    ^^^^^^^^^^^^^ --------------

error[E0277]: `?` couldn't convert the error to `ContractError`
  --> /tmp/diag_ch72_b.rs:22:16
   |
21 | fn handle_execute() -> Result<(), ContractError> {
   |                        ------------------------- expected `ContractError` because of this
22 |     parse_key()?;
   |     -----------^ the trait `From<StdError>` is not implemented for `ContractError`
   |     |
   |     this can't be annotated with `?` because it has type `Result<_, StdError>`
   |
note: `ContractError` needs to implement `From<StdError>`
  --> /tmp/diag_ch72_b.rs:15:1
   |
15 | enum ContractError { ZeroAmount }
   | ^^^^^^^^^^^^^^^^^^
   = note: the question mark operation (`?`) implicitly performs a conversion on the error value using the `From` trait

error[E0596]: cannot borrow `escrow` as mutable, as it is not declared as mutable
  --> /tmp/diag_ch72_b.rs:33:5
   |
33 |     escrow.release();
   |     ^^^^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
32 |     let mut escrow = Escrow { settled: false };
   |         +++
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **CosmWasm giữ trạng thái bên trong hợp đồng; Solana tách trạng thái ra tài khoản rời bên ngoài**: Sự đối lập nền tảng này quyết định mọi khác biệt về API, cách phân quyền, thông lượng và bề mặt tấn công giữa hai hệ sinh thái.
2. **Hệ thống kiểu Rust và Mô hình Actor là lớp phòng vệ tĩnh cho CosmWasm**: `Deps` (chỉ đọc) tách biệt khỏi `DepsMut` (đọc–ghi) ở thời gian biên dịch; còn cơ chế trả về `Response.messages` thực thi sau khi hàm kết thúc chặn đứng tái nhập đồng bộ, song hành cùng thứ tự Checks–Effects–Interactions.
3. **Trên Solana, mọi tài khoản đầu vào đều có thể giả mạo nếu thiếu kiểm tra đủ lớp**: Thiếu một trong các phép kiểm `is_signer`, `owner == program_id`, `is_writable`, byte định danh `Discriminator` hoặc tái tính địa chỉ `PDA` (kèm canonical bump và dấu phân cách hạt giống) đều mở đường cho các vụ tấn công tráo tài khoản trị giá hàng trăm triệu USD.
4. **PDA nằm ngoài đường cong Ed25519 nên không có khóa riêng vật lý**: Không cá nhân nào có thể ký thay mặt PDA; chỉ chương trình dẫn xuất ra nó mới được runtime Solana cấp quyền ký ảo trong lời gọi CPI (`invoke_signed`).
5. **Khai báo trước tài khoản Đọc/Ghi là chìa khóa cho lập lịch song song Sealevel**: Hai giao dịch chỉ đọc chung một tài khoản hoặc ghi vào các tập tài khoản rời nhau có thể chạy đồng thời trên nhiều lõi CPU, miễn là kiến trúc không dồn nút thắt vào một tài khoản nóng (*hot account*) chung.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Nâng cấp CW20 Chống Tranh đua Hạn mức: `increase_allowance` / `decrease_allowance` & `transfer_from_checked`)**:
   Một lỗ hổng kinh điển của hàm `Approve { spender, quantity }` dạng ghi đè trực tiếp (cả trong ERC-20 lẫn `TokenMsg::Approve` ở `ch72`) là điều kiện tranh đua (*race condition*): khi An muốn hạ hạn mức của Sàn từ `500` xuống `100`, Sàn có thể quan sát mempool, chèn giao dịch rút hết `500` ngay trước lệnh `Approve(100)` khớp, rồi sau đó lại rút thêm `100` mới — tổng cộng lấy `600`!
   - Mở rộng `TokenCw20` trên nền crate `ch72` với ba phương thức: `increase_allowance`, `decrease_allowance` (dùng `saturating_sub` về `0` khi trừ quá) và `transfer_from_checked`.
   - Bảo đảm `transfer_from_checked` kiểm tra toàn bộ điều kiện (`allowance >= amount`, `balance(owner) >= amount`, `balance(recipient).checked_add(amount)`) **trước** khi ghi bất kỳ khóa nào vào `Store`.
   - Viết `#[test]` và `fn main()` chứng minh giao dịch thất bại vì thiếu số dư giữ nguyên hạn mức cũ và giảm quá hạn mức sẽ bão hòa về `0`.

2. **Bài tập 2 (Trung bình — Bộ Kiểm tra Khai báo Kiểu Anchor & Định danh Loại Tài khoản Chống Type Confusion)**:
   Thay vì gọi thủ công từng hàm lẻ trong `CheckAccount`, hãy hiện thực hóa ý tưởng cốt lõi của khung Anchor:
   - Định nghĩa `pub enum Requirement { Signer, Writable, OwnedByProgram, Discriminator(u8) }` và `pub struct Constraint<'a> { pub name: &'a str, pub requirements: &'a [Requirement] }`.
   - Viết `pub fn check_all(accounts: &[Account], constraints: &[Constraint], program_id: &str) -> Result<(), SolanaError>` tái sử dụng trực tiếp các hàm của `CheckAccount` và kiểm tra byte đầu tiên `account.data.first() == Some(d)` cho `Discriminator(d)`.
   - Viết `#[test]` và `fn main()` kiểm chứng bộ kiểm tra bắt thành công lỗi nhầm lẫn kiểu tài khoản (*Account Type Confusion*) khi kẻ tấn công đưa một tài khoản có cùng kích thước dữ liệu và cùng `owner == COUNTER_PROGRAM_ID` nhưng khác byte định danh đầu tiên (`9` thay vì `7`).

3. **Bài tập 3 (Nâng cao — Bộ lập lịch Song song Phân biệt Đọc/Ghi Kiểu Sealevel `schedule_rw_parallel`)**:
   Hàm `schedule_parallel` trong `code/ch72/src/main.rs` coi tất cả tài khoản chạm tới đều là ghi (`Write`), nên bỏ lỡ khả năng nhiều giao dịch cùng **đọc** chung một tài khoản Oracle chạy đồng thời trong cùng một lô.
   - Sử dụng `Address` và `ParallelAnalysis` của crate `ch72`: định nghĩa `pub struct RwTx { pub reads: Vec<Address>, pub writes: Vec<Address> }`.
   - Cài đặt `pub fn schedule_rw_parallel(transactions: &[RwTx]) -> ParallelAnalysis` tuân thủ quy tắc `RwLock` và thứ tự nhân quả của Sealevel: giao dịch `i` xung đột nếu `writes` của nó chạm vào `reads`/`writes` đang hoạt động trong lô (hoặc của giao dịch đứng trước bị hoãn), hay `reads` của nó chạm vào `writes` đang hoạt động trong lô (hoặc của giao dịch đứng trước bị hoãn) — trong khi hai giao dịch cùng chỉ đọc chung một tài khoản hoàn toàn chạy song song được.
   - Viết `#[test]` và `fn main()` kiểm chứng: `3` giao dịch đầu cùng đọc `"OraclePrice"` (và ghi vào các PDA rời nhau `"U1"`, `"U2"`, `"U3"`) được xếp vào **Lô 0**, giao dịch thứ `4` **ghi** vào `"OraclePrice"` tách sang **Lô 1**, và giao dịch thứ `5` đọc `"OraclePrice"` đứng sau người ghi buộc phải chờ sang **Lô 2** (không nhảy cóc đọc giá cũ trước người ghi!).

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hàm trợ giúp `Self::key_allowance(owner, spender)` đã tồn tại dưới dạng hàm nội bộ (`fn`) trong `impl TokenCw20` — bạn có thể gọi nó từ một `impl TokenCw20` mới cùng nằm trong module! Hãy dùng `checked_add` cho `increase_allowance` (trả `ContractError::Overflow` nếu tràn) và `saturating_sub` cho `decrease_allowance`. Trong `transfer_from_checked`, thu thập mọi kiểm tra (`limit < amount`, `available < amount`, `checked_add` cho người nhận) xong xuôi rồi mới gọi ba lệnh ghi vào `store`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
impl TokenCw20 {
    pub fn increase_allowance(
        store: &mut Store,
        owner: &str,
        spender: &str,
        amount: Money,
    ) -> Result<Response, ContractError> {
        let current = TokenCw20::allowance(store, owner, spender);
        let new = current.checked_add(amount).ok_or(ContractError::Overflow)?;
        store.set(Self::key_allowance(owner, spender), &new.to_be_bytes());
        Ok(Response::new().event("increase_allowance", &[("owner", owner), ("spender", spender)]))
    }

    /// Giảm về 0 nếu trừ quá — an toàn hơn báo lỗi, vì ý định "thu hồi quyền"
    /// của chủ sở hữu vẫn được thực hiện trọn vẹn.
    pub fn decrease_allowance(store: &mut Store, owner: &str, spender: &str, amount: Money) -> Response {
        let new = TokenCw20::allowance(store, owner, spender).saturating_sub(amount);
        store.set(Self::key_allowance(owner, spender), &new.to_be_bytes());
        Response::new().event("decrease_allowance", &[("owner", owner), ("spender", spender)])
    }

    pub fn transfer_from_checked(
        store: &mut Store,
        caller: &str,
        owner: &str,
        recipient: &str,
        amount: Money,
    ) -> Result<Response, ContractError> {
        if amount == 0 {
            return Err(ContractError::ZeroAmount);
        }
        // KIỂM TRA hết trước: hạn mức, số dư, tràn số — chưa ghi gì cả.
        let limit = TokenCw20::allowance(store, owner, caller);
        if limit < amount {
            return Err(ContractError::Forbidden { addr: caller.into() });
        }
        let available = store.balance(owner);
        if available < amount {
            return Err(ContractError::InsufficientFunds { needed: amount, available });
        }
        let received = store
            .balance(recipient)
            .checked_add(amount)
            .ok_or(ContractError::Overflow)?;

        // TÁC ĐỘNG sau: mọi điều kiện đã thoả nên các lệnh ghi không thể hỏng giữa chừng.
        store.set(Self::key_allowance(owner, caller), &(limit - amount).to_be_bytes());
        store.set_balance(owner, available - amount);
        store.set_balance(recipient, received);

        Ok(Response::new().event("transfer_from", &[("from", owner), ("to", recipient)]))
    }
}

#[test]
fn failed_checked_transfer_leaves_no_trace() {
    let mut store = Store::default();
    TokenCw20::create(&mut store, "An", 100);
    TokenCw20::increase_allowance(&mut store, "An", "San", 500).unwrap();
    // Hạn mức đủ (500) nhưng số dư không đủ (100) → lỗi, KHÔNG được trừ hạn mức
    assert!(TokenCw20::transfer_from_checked(&mut store, "San", "An", "Binh", 200).is_err());
    assert_eq!(TokenCw20::allowance(&store, "An", "San"), 500);
    TokenCw20::transfer_from_checked(&mut store, "San", "An", "Binh", 60).unwrap();
    assert_eq!((store.balance("An"), store.balance("Binh")), (40, 60));
    TokenCw20::decrease_allowance(&mut store, "An", "San", 10_000);
    assert_eq!(TokenCw20::allowance(&store, "An", "San"), 0, "trừ quá thì về 0");
}

fn main() {
    let mut store = Store::default();
    TokenCw20::create(&mut store, "An", 1_000);
    TokenCw20::increase_allowance(&mut store, "An", "San", 300).unwrap();
    TokenCw20::transfer_from_checked(&mut store, "San", "An", "Binh", 200).unwrap();
    assert_eq!(TokenCw20::allowance(&store, "An", "San"), 100);
    TokenCw20::decrease_allowance(&mut store, "An", "San", 500);
    assert_eq!(TokenCw20::allowance(&store, "An", "San"), 0);
    println!("Bài tập 1 OK: increase/decrease_allowance và transfer_from_checked an toàn!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Duyệt song song `accounts.iter().zip(constraints)` sau khi chắc chắn `accounts.len() >= constraints.len()` (nếu thiếu tài khoản thì trả về `Err(SolanaError::MissingAccount(accounts.len()))` hoặc `constraints.len()`). Với mỗi `Requirement`, ủy quyền trực tiếp cho `CheckAccount::must_be_signer`, `CheckAccount::must_be_writable`, `CheckAccount::must_be_owned_by`, và riêng `Requirement::Discriminator(d)` kiểm tra `account.data.first() != Some(d)` để phát hiện nhầm lẫn kiểu tài khoản ngay cả khi hai cấu trúc có cùng kích thước byte.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    Signer,
    Writable,
    OwnedByProgram,
    Discriminator(u8),
}

pub struct Constraint<'a> {
    pub name: &'a str,
    pub requirements: &'a [Requirement],
}

/// Cùng bốn phép kiểm mà `CheckAccount` cung cấp lẻ, nhưng ở dạng KHAI BÁO
/// kèm kiểm tra Discriminator chống nhầm lẫn kiểu tài khoản.
pub fn check_all(
    accounts: &[Account],
    constraints: &[Constraint],
    program_id: &str,
) -> Result<(), SolanaError> {
    if accounts.len() < constraints.len() {
        return Err(SolanaError::MissingAccount(accounts.len()));
    }
    for (account, c) in accounts.iter().zip(constraints) {
        let _ = c.name;
        for req in c.requirements {
            match req {
                Requirement::Signer => CheckAccount::must_be_signer(account)?,
                Requirement::Writable => CheckAccount::must_be_writable(account)?,
                Requirement::OwnedByProgram => CheckAccount::must_be_owned_by(account, program_id)?,
                Requirement::Discriminator(d) => {
                    if account.data.first() != Some(d) {
                        return Err(SolanaError::WrongOwner {
                            account: account.address.clone(),
                            expected: format!("type#{d}"),
                            actual: format!("type#{:?}", account.data.first()),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn declarative_checks_catch_every_missing_property() {
    let mut accounts = vec![
        Account {
            address: "An".into(),
            owner: "system".into(),
            lamports: 1,
            data: vec![],
            is_signer: true,
            is_writable: false,
            is_executable: false,
        },
        Account {
            address: CounterProgram::counter_address("An"),
            owner: COUNTER_PROGRAM_ID.into(),
            lamports: 1,
            data: vec![7, 0, 0, 0],
            is_signer: false,
            is_writable: true,
            is_executable: false,
        },
    ];
    let constraints = [
        Constraint { name: "user", requirements: &[Requirement::Signer] },
        Constraint {
            name: "counter",
            requirements: &[
                Requirement::Writable,
                Requirement::OwnedByProgram,
                Requirement::Discriminator(7),
            ],
        },
    ];
    assert!(check_all(&accounts, &constraints, COUNTER_PROGRAM_ID).is_ok());
    accounts[1].data[0] = 9; // tài khoản khác kiểu, cùng kích thước và cùng owner!
    assert!(matches!(
        check_all(&accounts, &constraints, COUNTER_PROGRAM_ID),
        Err(SolanaError::WrongOwner { .. })
    ));
}

fn main() {
    let accounts = vec![
        Account {
            address: "An".into(),
            owner: "system".into(),
            lamports: 1,
            data: vec![],
            is_signer: true,
            is_writable: false,
            is_executable: false,
        },
        Account {
            address: CounterProgram::counter_address("An"),
            owner: COUNTER_PROGRAM_ID.into(),
            lamports: 1,
            data: vec![7, 1, 2, 3],
            is_signer: false,
            is_writable: true,
            is_executable: false,
        },
    ];
    let constraints = [
        Constraint { name: "user", requirements: &[Requirement::Signer] },
        Constraint {
            name: "counter",
            requirements: &[Requirement::Writable, Requirement::OwnedByProgram, Requirement::Discriminator(7)],
        },
    ];
    check_all(&accounts, &constraints, COUNTER_PROGRAM_ID).unwrap();
    println!("Bài tập 2 OK: bộ kiểm tra khai báo kiểu Anchor xác minh đủ 4 lớp.");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong mỗi lô chạy song song (`batch`), hãy duy trì hai cặp danh sách tham chiếu: `batch_reads`/`batch_writes` (các tài khoản đã vào lô hiện tại) và `pending_reads`/`pending_writes` (các tài khoản của những giao dịch đi trước vừa bị hoãn lại). Một giao dịch `tx` bị xung đột nếu:
1. `tx.writes` chạm vào `batch_writes`, `batch_reads`, `pending_writes` hoặc `pending_reads`; **HOẶC**
2. `tx.reads` chạm vào `batch_writes` hoặc `pending_writes`.
Khi `tx` bị hoãn, nhớ đưa tài khoản của nó vào `pending_reads`/`pending_writes` để giao dịch đứng sau không thể "nhảy cóc" qua mặt giao dịch `tx` (vi phạm thứ tự nhân quả Read-After-Write)! Ngược lại, hai giao dịch cùng chỉ đọc chung một tài khoản hoàn toàn chạy song song được.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RwTx {
    pub reads: Vec<Address>,
    pub writes: Vec<Address>,
}

pub fn schedule_rw_parallel(transactions: &[RwTx]) -> ParallelAnalysis {
    let mut batches: Vec<Vec<usize>> = Vec::new();
    let mut scheduled = vec![false; transactions.len()];
    let mut remaining = transactions.len();

    while remaining > 0 {
        let mut batch = Vec::new();
        let mut batch_reads: Vec<&Address> = Vec::new();
        let mut batch_writes: Vec<&Address> = Vec::new();
        let mut pending_reads: Vec<&Address> = Vec::new();
        let mut pending_writes: Vec<&Address> = Vec::new();

        for (i, tx) in transactions.iter().enumerate() {
            if scheduled[i] {
                continue;
            }
            let write_conflict = tx.writes.iter().any(|w| {
                batch_writes.contains(&w)
                    || batch_reads.contains(&w)
                    || pending_writes.contains(&w)
                    || pending_reads.contains(&w)
            });
            let read_conflict = tx
                .reads
                .iter()
                .any(|r| batch_writes.contains(&r) || pending_writes.contains(&r));

            if write_conflict || read_conflict {
                // Giữ bất biến nhân quả: không cho giao dịch sau nhảy cóc khi có xung đột với tx bị hoãn.
                pending_reads.extend(tx.reads.iter());
                pending_writes.extend(tx.writes.iter());
                continue;
            }

            batch.push(i);
            batch_reads.extend(tx.reads.iter());
            batch_writes.extend(tx.writes.iter());
            scheduled[i] = true;
            remaining -= 1;
        }
        batches.push(batch);
    }

    ParallelAnalysis {
        num_transactions: transactions.len(),
        batch_count: batches.len(),
        batches,
    }
}

#[test]
fn sealevel_rw_allows_concurrent_reads_and_preserves_causal_order() {
    let txs = vec![
        RwTx { reads: vec!["OraclePrice".into()], writes: vec!["U1".into()] },
        RwTx { reads: vec!["OraclePrice".into()], writes: vec!["U2".into()] },
        RwTx { reads: vec!["OraclePrice".into()], writes: vec!["U3".into()] },
        RwTx { reads: vec![], writes: vec!["OraclePrice".into()] }, // Writer đẩy sang Lô 1
        RwTx { reads: vec!["OraclePrice".into()], writes: vec!["U4".into()] }, // Phải chờ sau Writer (Lô 2)
    ];
    let plan = schedule_rw_parallel(&txs);
    assert_eq!(plan.batch_count, 3);
    assert_eq!(plan.batches[0], vec![0, 1, 2]);
    assert_eq!(plan.batches[1], vec![3]);
    assert_eq!(plan.batches[2], vec![4]);
}

fn main() {
    let txs = vec![
        RwTx { reads: vec!["Oracle".into()], writes: vec!["A".into()] },
        RwTx { reads: vec!["Oracle".into()], writes: vec!["B".into()] },
        RwTx { reads: vec!["Oracle".into()], writes: vec!["C".into()] },
        RwTx { reads: vec![], writes: vec!["Oracle".into()] },
        RwTx { reads: vec!["Oracle".into()], writes: vec!["D".into()] },
    ];
    let plan = schedule_rw_parallel(&txs);
    assert_eq!(plan.batches, vec![vec![0, 1, 2], vec![3], vec![4]]);
    println!(
        "Bài tập 3 OK: 3 giao dịch đọc Oracle chạy chung Lô 0, writer ở Lô 1, đọc sau ở Lô 2 ({:?})",
        plan.batches
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Satoshi Nakamoto — *Bitcoin: A Peer-to-Peer Electronic Cash System* (2008) & NIST *FIPS 180-4: Secure Hash Standard (SHA-256)*.
2. Petar Maymounkov & David Mazières — *Kademlia: A Peer-to-Peer Information System Based on the XOR Metric* (IPTPS, 2002) & Miguel Castro, Barbara Liskov — *Practical Byzantine Fault Tolerance* (OSDI, 1999).
3. Gavin Wood — *Ethereum Yellow Paper* (Keccak-256, RLP, EIP-1559), *Ethereum Contract ABI Specification*, & *CosmWasm / Solana Runtime Architecture*.
