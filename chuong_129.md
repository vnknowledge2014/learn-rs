# Chương 129: Mật mã Học Ứng dụng Hiện đại — Constant-Time, ChaCha20-Poly1305, HKDF, X25519 & TLS 1.3 (Applied Modern Cryptography & TLS 1.3)

> **Phạm vi thực thi (Clean-Room RFC vs Production Hardware Security):** Toàn bộ các nguyên thủy trong [code/ch129/src/main.rs](./code/ch129/src/main.rs) (`ct_eq`, `SHA-256`, `HMAC-SHA256`, `HKDF`, `ChaCha20-Poly1305`, `X25519`, `TLS 1.3 Key Schedule & Handshake`) được viết thuần Rust 2024 `std` (`0` crate ngoài, `#![forbid(unsafe_code)]`) và xác minh **từng byte một** trước các vector kiểm thử chính thức của **FIPS 180-4**, **RFC 4231**, **RFC 5869**, **RFC 7748**, **RFC 8439** và **RFC 8446**. **Cảnh báo sản xuất:** Trong phần mềm thực tế, **KHÔNG BAO GIỜ tự triển khai mật mã học để phục vụ người dùng cuối** — trình biên dịch tối ưu LLVM vẫn có thể chèn nhánh bí mật khi hạ bậc code cao cấp hoặc để sót bản sao khóa trong thanh ghi. Trên sản xuất, luôn dùng **`ring`**, **`rustls`**, **`chacha20poly1305`**, **`x25519-dalek`** và **`zeroize`** đã được kiểm toán hợp ngữ và chống kênh kề; mục đích chương này là nắm tường tận cơ chế toán học để đọc hiểu đặc tả và tránh dùng sai API mật mã.

## Giới thiệu & Mục tiêu học tập

Tại [Chương 101](./chuong_101.md), chúng ta từng phân tích cơ chế xác thực cũ kỹ (LM/NTLM, RC4-HMAC Kerberos) nhằm nhận diện điểm yếu trong kiểm toán bảo mật. Khi xây dựng hệ thống mạng hiện đại — từ xác thực phiên, ví tài sản, tới giao tiếp bảo mật HTTPS — kỹ sư cần hiểu **bộ giao thức mật mã học hiện đại (Modern Applied Cryptography)** được thiết kế ngay từ đầu để khắc phục toàn bộ lỗi lịch sử của DES, RC4, CBC Padding Oracle hay RSA PKCS#1 v1.5:

1. **Thực thi thời gian hằng (Constant-Time Execution)**: Một hàm kiểm tra MAC dùng `a == b` trong Rust trả về `false` ngay tại byte đầu tiên sai lệch. Qua mạng cục bộ hoặc đo thời gian đáp ứng trung bình, kẻ tấn công dùng thuật toán thử từng byte có thể đoán trọn thẻ 16 byte trong tối đa $16 \times 256 = 4{,}096$ lần thử thay vì $2^{128}$!
2. **Xác thực đồng thời Mã hóa (`AEAD` — Authenticated Encryption with Associated Data)**: Đừng bao giờ tự ghép mã hóa dòng với MAC kiểu MAC-then-Encrypt. **ChaCha20-Poly1305 (RFC 8439)** là thuật toán ARX (*Add-Rotate-XOR*, không cần S-box tra bảng dễ dính *cache-timing*) kết hợp xác thực đa thức trên trường hữu hạn nguyên tố $2^{130} - 5$.
3. **Trao đổi khóa trên đường cong Montgomery (`X25519`) & Khung khóa phân tầng (`TLS 1.3`)**: Khác với các đường cong NIST thời cũ đòi hỏi kiểm tra nhiều trường hợp ngoại lệ vô cực, **Curve25519 (Bernstein, 2006)** thực hiện thang Montgomery hoàn toàn đều nhịp bằng `ct_cswap`, còn **TLS 1.3 (RFC 8446)** dùng `HKDF` băm transcript bắt tay để dẫn xuất khóa tách biệt từng chiều giao tiếp kèm Perfect Forward Secrecy (PFS).

Bảng ánh xạ các thành phần được xác minh trực tiếp trong [code/ch129/src/main.rs](./code/ch129/src/main.rs) với `32` bài kiểm thử đơn vị:

| Thành phần (`ch129`) | Chuẩn tham chiếu | Vector kiểm thử xác minh chính thức |
|---|---|---|
| `ct_eq`, `ct_select_u8`, `ct_cswap` | Ngăn rò rỉ thời gian | Không rẽ nhánh theo dữ liệu bí mật qua `black_box` & bitmask |
| `sha256`, `hmac_sha256`, `hkdf_extract/expand` | FIPS 180-4, RFC 4231, RFC 5869 | Khớp byte-for-byte `""`, `"abc"`, Case 1/2/6 & RFC 5869 App A.1 Case 1 |
| `chacha20_block`, `poly1305_mac`, `aead_*` | RFC 8439 (§2.3.2, §2.4.2, §2.5.2, §2.8.2) | Khớp từng byte bản mã + Tag + từ chối khi sửa 1 bit AAD/Nonce/Tag |
| `x25519_raw`, `x25519_ecdh` | RFC 7748 (§5.2 & §6.1) | Khớp cặp khóa Alice/Bob & từ chối mọi điểm bậc thấp sinh toàn `0` |
| `Tls13KeySchedule`, `handshake_tls13`, `TlsChannel` | RFC 8446 (§5.3, §4.4.4, §7.1) | Đủ 3 tầng Early/Handshake/Master Secret, `Finished` HMAC & replay guard |

Mục tiêu học tập:
- Hiểu tại sao nhánh `if` và chỉ mục mảng phụ thuộc khóa bí mật mở ra lỗ hổng Timing / Cache Attack, và cách viết `ct_eq`, `ct_select_u8`, `ct_cswap`.
- Nắm trọn phép toán ARX của **ChaCha20** và thuật toán đánh giá đa thức trên $\mathbb{F}_{2^{130}-5}$ của **Poly1305**, cùng nguyên tắc ghép **Encrypt-then-MAC AEAD** với khóa dùng đúng một lần (`counter = 0`).
- Hiểu vai trò tách biệt cặp `(Extract, Expand)` của **HKDF** với nhãn ngữ cảnh `"tls13 "` trong dẫn xuất khóa phân cấp.
- Thực hiện thành công thang Montgomery **X25519** trong $\mathbb{F}_{2^{255}-19}$ và vòng đời bắt tay **1-RTT TLS 1.3**.

---

## 1. Constant-Time Programming — Vì sao `==` Giết Chết Mật Mã Học

Trong mật mã ứng dụng, kẻ tấn công không chỉ đọc bản mã; họ đo **thời gian xử lý (timing)** đến mức nano-giây và mẫu truy cập cache L1 (*Flush+Reload*, *Prime+Probe*). Mọi tối ưu của CPU hiện đại đều vô tình trở thành ăng-ten phát lộ khóa bí mật nếu xuất hiện một trong hai hành vi:
1. **Rẽ nhánh phụ thuộc bí mật (`if secret_bit == 1 { ... }`)**: Bộ dự đoán nhánh (Branch Predictor) đoán đúng hay sai làm lệch hàng chục chu kỳ CPU; ngoài ra, `==` giữa hai lát cắt `&[u8]` luôn thoát sớm tại vị trí byte đầu tiên không khớp (`short-circuit`).
2. **Tra bảng phụ thuộc bí mật (`sbox[secret_byte]`)**: Một số cài đặt AES cũ dùng bảng tra T-table 4KB khiến phần tử `sbox[k]` được tải vào dòng cache khác nhau tùy giá trị khóa `k`.

Giải pháp trong `ch129` áp dụng ba mẫu chuẩn hóa:
- **`ct_eq(a, b)`**: Nếu độ dài bằng nhau, gộp XOR từng cặp byte vào `diff |= black_box(x ^ y)` — luôn đi hết 100% độ dài `a`, tuyệt đối không thoát sớm! Bước cuối chuyển `diff == 0` thành `bool` bằng phép toán số học không nhánh: `(u16::from(black_box(diff)).wrapping_sub(1) >> 15) == 1`.
- **`ct_select_u8(choice, a, b)`**: Tạo mặt nạ `mask = 0u8.wrapping_sub(choice & 1)` (thu `0xFF` nếu `choice == 1`, `0x00` nếu `choice == 0`), rồi tính `(a & mask) | (b & !mask)`.
- **`ct_cswap(swap, &mut x, &mut y)`**: Với mỗi trong 16 thanh ghi 16-bit của phần tử trường `Curve25519`, tính mặt nạ 64-bit `mask` và thực hiện ba phép XOR tuần tự: `t = mask & (x[i] ^ y[i]); x[i] ^= t; y[i] ^= t;`. Bất kể bit bí mật của khóa là `0` hay `1`, CPU chạy số lượng lệnh và mẫu truy cập RAM **giống hệt nhau**.

> **Lưu ý về `std::hint::black_box`:** Ngay cả khi bạn viết toán tử bitwise không nhánh, các pass tối ưu hóa hiện đại của LLVM (như *Loop Unswitching* hay *SimplifyCFG*) rất thông minh đến mức có thể phát hiện `0 - bit` rồi *tự chuyển ngược lại* thành lệnh rẽ nhánh `cmp + jne` nếu kiến trúc CPU đó dự đoán được nhánh rẻ hơn! Truyền qua `std::hint::black_box` (hoặc trên sản xuất dùng crate **`subtle`** với đọc/ghi volatile ở cấp assembly) ngăn trình biên dịch suy luận để gộp nhánh.

---

## 2. ChaCha20-Poly1305 AEAD (RFC 8439)

Khác với AES vốn cần phần cứng chuyên dụng (`AES-NI` trên x86 hoặc `ARMv8 Crypto Extensions`) để đạt tốc độ cao mà không rò rỉ cache-timing, **ChaCha20** của Daniel J. Bernstein chỉ dùng **ba phép toán cực nhanh và 100% thời gian hằng trên mọi CPU**: Cộng modulo $2^{32}$ (`wrapping_add`), XOR (`^`) và Xoay bit (`rotate_left`) — gọi là thiết kế **ARX**.

### Cấu trúc Ma trận 4x4 & Quarter-Round của ChaCha20
Hàm sinh khối `chacha20_block(key, counter, nonce)` khởi tạo ma trận 16 từ `u32` ($4 \times 4$):

```text
  ┌────────────┬────────────┬────────────┬────────────┐
  │ "expa"     │ "nd 3"     │ "2-by"     │ "te k"     │  Hằng số ("expand 32-byte k")
  ├────────────┼────────────┼────────────┼────────────┤
  │ key[0..4]  │ key[4..8]  │ key[8..12] │ key[12..16]│  Khóa 256-bit (nửa đầu)
  ├────────────┼────────────┼────────────┼────────────┤
  │ key[16..20]│ key[20..24]│ key[24..28]│ key[28..32]│  Khóa 256-bit (nửa sau)
  ├────────────┼────────────┼────────────┼────────────┤
  │ counter    │ nonce[0..4]│ nonce[4..8]│nonce[8..12]│  Bộ đếm 32-bit + Nonce 96-bit
  └────────────┴────────────┴────────────┴────────────┘
     │
     ▼  10 vòng lặp x (4 Quarter-Round Cột + 4 Quarter-Round Chéo = 20 vòng)
     ▼  Cộng cộng-tràn-mất (wrapping_add) với trạng thái ban đầu chống đảo ngược!
```

### Poly1305 & Ghép Đôi Encrypt-then-MAC (RFC 8439 §2.8)
**Poly1305** xem thông điệp thành các khối 16 byte nối tiếp làm hệ số $c_1, c_2, \dots, c_q$ của một đa thức rồi tính giá trị tại khóa bí mật $r$ (được xóa một số bit gọi là *clamping* để tăng tốc nhân không tràn) trên trường nguyên tố $p = 2^{130} - 5$:

$$\text{Tag} = \left( \left( \sum_{i=1}^{q} c_i \cdot r^{q - i + 1} \right) \bmod (2^{130} - 5) + s \right) \bmod 2^{128}$$

Chìa khóa sinh tử của AEAD là cách phối hợp giữa `counter = 0` và `counter >= 1`:

```text
  ChaCha20(key, nonce, counter = 0) ──► 32 byte đầu = One-Time Key (r || s) cho Poly1305
  ChaCha20(key, nonce, counter = 1..) XOR plaintext ──► ciphertext
                                                              │
  Poly1305(OTK, aad || pad16 || ciphertext || pad16 || le64(len_aad) || le64(len_ct)) ──► Tag 16B
```

Vì mỗi cặp `(key, nonce)` sinh ra một **One-Time Key `(r, s)` duy nhất cho đúng một gói tin**, không bao giờ được phép tái sử dụng cùng một `(key, nonce)` cho hai thông điệp khác nhau: nếu trùng nonce, hai bản mã XOR với nhau làm lộ trực tiếp `P1 XOR P2`, và hai Tag Poly1305 chia sẻ cùng `(r, s)` cho phép giải phương trình đa thức modulo $2^{130}-5$ để tìm ra `r` và **giả mạo mọi chữ ký tương lai**. Trong `ch129`, cả 4 vector trong RFC 8439 (§2.3.2, §2.4.2, §2.5.2, §2.8.2) đều khớp từng byte với kết quả thử nghiệm.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Tại sao hàm `aead_chacha20_poly1305_decrypt` **bắt buộc** phải gọi `ct_eq(&expected_tag, tag)` và trả lỗi `AuthenticationFailed` **trước khi** chạy `chacha20_xor` để giải mã `ciphertext`?

**Phân tích:** Đó là nguyên lý **Verify-before-Decrypt (Encrypt-then-MAC)** bảo vệ chống mọi tấn công oracle giải mã (Decryption Oracle Attacks). Nếu giải mã trước khi kiểm tra Tag (hoặc làm một bước xử lý dữ liệu giải mã như giải nén/parse JSON rồi mới kiểm Tag), kẻ tấn công có thể quan sát lỗi giải nén hay lỗi parser hoặc thời gian phản hồi để suy ngược nội dung bản rõ từng byte một. Từ chối tức thì trong thời gian hằng ngay khi sai Tag bảo đảm không một byte nào của bản mã chưa xác thực được đưa vào xử lý ứng dụng!

</details>

---

## 3. SHA-256, HMAC-SHA256 & HKDF (RFC 5869)

Tại sao không băm thẳng `sha256(shared_secret || "key")` để sinh khóa phiên?
1. **Length-Extension Attack** trên hàm băm Merkle-Damgard (`SHA-256`, `SHA-512`): nếu kẻ tấn công biết `H(k || m)` và độ dài `k || m`, chúng có thể tính hợp lệ `H(k || m || padding || m')` mà chẳng cần biết khóa `k`! **HMAC-SHA256** (`H((k ^ opad) || H((k ^ ipad) || m))`) miễn nhiễm hoàn toàn với lỗi này.
2. **Phân tách Extract & Expand (`HKDF` — Krawczyk, 2010)**: Khóa bí mật thu từ trao đổi khóa ECDH có tính chất toán học đều nhưng *chưa* phân bố đồng đều trên từng bit (entropy cô đặc không đều). **HKDF** chia làm hai bước rõ ràng:
   - `HKDF-Extract(salt, IKM) -> PRK`: dùng HMAC rút chiết một **Pseudorandom Key (`PRK`)** 256-bit giàu entropy đồng đều.
   - `HKDF-Expand(PRK, info, L) -> OKM`: mở rộng từ `PRK` kèm chuỗi ngữ cảnh `info` (tên giao thức, tên phiên, vai trò client/server) thành nhiều khóa độc lập dài tùy ý. Nếu sai một ký tự trong `info`, toàn bộ khóa đầu ra thay đổi không tương quan (**Domain Separation**).

---

## 4. X25519 ECDH trên trường hữu hạn GF(2^255 - 19) (RFC 7748)

Đường cong **Curve25519** định nghĩa trên trường nguyên tố $p = 2^{255} - 19$ theo phương trình Montgomery:

$$y^2 = x^3 + 486662 x^2 + x \pmod{2^{255} - 19}$$

Điểm đột phá kỹ thuật khiến Curve25519/X25519 thống trị TLS 1.3, WireGuard, SSH và Signal nằm ở ba đặc tính:
1. **Chỉ dùng tọa độ `x` (tỷ số projective `X / Z`)**: Thang Montgomery tính được $x([k]P)$ chỉ cần biết $x(P)$ — hoàn toàn không cần giải tọa độ $y$ phức tạp hay phân biệt các trường hợp cộng hai điểm trùng nhau trên đường cong Weierstrass!
2. **Số học không tràn với 16 limb `i64` radix-$2^{16}$**: Vì $2^{255} \equiv 19 \pmod p$, nên $2^{256} \equiv 38 \pmod p$! Khi nhân hai mảng 16 thanh ghi 16-bit (`fe_mul`), mọi số hạng bậc cao `i + j >= 16` được gập lại ngay vào vị trí thấp bằng phép nhân đơn giản `38 * t[i + 16]`, sau đó hai lượt `car25519` rút gọn mọi thanh ghi về vừa khít 16 bit có dấu mà không hề chia lấy dư phức tạp hay rẽ nhánh!
3. **Kẹp khóa (Scalar Clamping) & Kiểm tra Điểm bậc thấp (`all-zero check`)**:
   - RFC 7748 kẹp `k[0] &= 248` (xóa 3 bit thấp chia hết cho $8$, diệt nhóm con xoắn nhỏ), `k[31] &= 127` và `k[31] |= 64` (cố định bit cao nhất ở $2^{254}$ để thang luôn chạy đúng 255 bước không lộ độ dài vô hướng).
   - Khi đối tác gửi một khóa công khai ác ý có bậc nhỏ (như `0` hoặc `1`), kết quả phép nhân với số nhân chia hết cho $8$ luôn sụp về điểm vô cực biểu diễn bằng mảng 32 byte toàn số `0` (`[0u8; 32]`). Do đó, `x25519_ecdh` **bắt buộc** gọi `ct_eq(&shared, &[0u8; 32])` và trả lỗi `CryptoError::WeakSharedSecret` per RFC 7748 §6.1!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Tại sao hàm `unpack25519` xóa bit cao nhất (`out[15] &= 0x7fff`, tức xóa bit thứ 255) trước khi thực hiện thang Montgomery X25519?

**Phân tích:** Theo đặc tả **RFC 7748 §5**, mọi phần tử của trường nguyên tố $\mathbb{F}_{2^{255}-19}$ được mã hóa vừa trong $255$ bit (`0..254`). Bit thứ `255` nằm ngoài phạm vi biểu diễn trường; RFC bắt buộc bên nhận phải **bỏ qua (mask off)** bit này để đảm bảo hai biểu diễn có bit `255` bằng `0` hay `1` (ví dụ cố tình dùng kênh kề nhúng bit đánh dấu ở MSB) cho ra cùng một phần tử trường hợp lệ duy nhất (`x25519_clears_bit_255_per_rfc_7748`).

</details>

---

## 5. Lịch Trình Khóa & Bắt Tay 1-RTT TLS 1.3 (RFC 8446)

Giao thức **TLS 1.3** cắt giảm số vòng đi-về (RTT) khi thiết lập kết nối từ 2-RTT xuống còn **1-RTT**, đồng thời gắn chặt toàn bộ khóa mã hóa vào **Transcript Hash (`SHA-256` của mọi gói bắt tay đã trao đổi)**:

```text
  0 (hoặc PSK) ──► HKDF-Extract ──► Early Secret
                                        │
                        Derive-Secret(..., "derived", "")
                                        ▼
  X25519 Shared Secret ──────────► HKDF-Extract ──► Handshake Secret
                                        │              ├─► "c hs traffic" (trên CH||SH)
                                        │              └─► "s hs traffic" (trên CH||SH)
                        Derive-Secret(..., "derived", "")
                                        ▼
  [0u8; 32] ─────────────────────► HKDF-Extract ──► Master Secret
                                                       ├─► "c ap traffic" (trên toàn bộ HS)
                                                       └─► "s ap traffic" (trên toàn bộ HS)
```

Ba bất biến an toàn cốt lõi của `Tls13KeySchedule` & `TlsChannel` trong `ch129`:
1. **Nhãn phân tách `"tls13 "` (`hkdf_expand_label`)**: Mọi khóa `key` (32B), `iv` (12B), `finished` key đều dẫn xuất từ nhãn riêng bắt đầu bằng `"tls13 "`, ngăn tuyệt đối việc tái sử dụng nhầm vật liệu khóa giữa hai mục đích hoặc hai phiên bản giao thức.
2. **Bảo vệ toàn vẹn Transcript qua `Finished` MAC**: Ngay trước khi chuyển sang khóa ứng dụng, Server ký `HMAC-SHA256(finished_key, H(CH || SH))` và Client kiểm chứng bằng `verify_tls13_finished` (dùng `ct_eq`); rồi Client làm tương tự trên toàn bộ transcript gồm cả `ServerFinished`. Chỉ cần kẻ tấn công xen giữa (MITM) chỉnh sửa dù chỉ 1 bit thuật toán trong `ClientHello`, `Finished` sập lập tức!
3. **Per-Record Nonce = `IV XOR seq` & Chống phát lại (Anti-Replay)**: Khác TLS 1.2 gửi nonce tường minh tốn băng thông, TLS 1.3 tính âm thầm `nonce = IV XOR big_endian_64(seq)` và tăng đơn điệu `send_seq`/`recv_seq` (`checked_add(1)` trả `SequenceOverflow` trước khi tràn `u64::MAX` để không bao giờ lặp lại `(key, nonce)`!). Chỉ một gói tin đến sai thứ tự hay bị phát lại (`rec.seq != self.recv_seq`) đều bị từ chối tức thì.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử một hệ thống cố tình thiết kế tầng `TlsChannel::seal` để giữ bí mật cao nhưng cho phép `send_seq` tự động quay vòng (`wrapping_add(1)`) về `0` sau khi gửi đủ $2^{64}$ bản ghi thay vì ngắt kết nối bằng `SequenceOverflow`. Điều này phạm lỗi nghiêm trọng gì?

**Phân tích:** Khi `send_seq` quay về `0`, nó tạo lại đúng `nonce = IV XOR 0` cho cùng khóa phiên `key` đã dùng ở bản ghi đầu tiên (`seq = 0`)! Trong **ChaCha20-Poly1305**, việc tái sử dụng `(key, nonce)` phá hủy hoàn toàn cả tính mật (keystream trùng lặp khiến $C_1 \oplus C_2 = P_1 \oplus P_2$) lẫn tính xác thực (hai thẻ Poly1305 dùng chung khóa một lần `(r, s)` cho phép phục hồi $r$ và giả mạo bản ghi bất kỳ). Đây là lý do RFC 8446 §5.3 bắt buộc ngắt kết nối hoặc cập nhật khóa (`KeyUpdate`) trước khi `seq` chạm giới hạn $2^{64} - 1$.

</details>

---

## Đối chiếu Lỗi Ngây thơ vs Thiết kế An toàn & Bảng Cạm Bẫy Mật Mã

| Hạng mục bảo mật | ❌ Thiết kế ngây thơ (Rủi ro phá vỡ mật mã) | ✅ Thiết kế chuẩn RFC trong `ch129` |
|---|---|---|
| Kiểm tra thẻ xác thực | `if tag == expected` (thoát sớm ở byte sai đầu tiên) | `ct_eq(&expected, tag)` duyệt hết mảng + `black_box` |
| Trình tự giải mã AEAD | Giải mã `plaintext` trước rồi mới kiểm tra `MAC` | Xác thực `Tag` hoàn tất trước khi giải mã (Encrypt-then-MAC) |
| Xử lý `X25519` | Không xóa bit `255` hoặc bỏ qua kiểm tra bí mật toàn `0` | Kẹp scalar, mask MSB `0x7fff`, kiểm tra `WeakSharedSecret` |
| Dùng Nonce AEAD | Sinh nonce ngẫu nhiên lặp lại hoặc quay vòng bộ đếm | `nonce = IV XOR be64(seq)` + `checked_add(1)` chống trùng |
| Tái tạo khóa TLS | Tự ghép `sha256(shared \|\| "key")` dễ dính Length-Extension | `HKDF-Extract` + `hkdf_expand_label("tls13 ...")` gắn `transcript_hash` |

| Lỗi Rust / thiết kế thường gặp | Nguyên nhân gốc | Hướng xử lý đúng |
|---|---|---|
| `clippy::chunks_exact_to_as_chunks` | Dùng `chunks_exact(64)` với kích thước hằng trên Rust 2024 | Dùng `.as_chunks::<64>().0` vừa sạch lint vừa giúp compiler tối ưu tĩnh |
| Lộ khóa trên Heap / Stack | Giữ `key: Vec<u8>` không xóa sau khi hủy phiên | Trong sản xuất dùng kiểu cố định kích thước + `ZeroizeOnDrop` |
| Tối ưu LLVM bỏ hằng thời gian | Phép gán điều kiện đơn giản bị CPU hạ thành lệnh nhánh | Bọc biến kiểm tra qua `std::hint::black_box` (hoặc crate `subtle`) |

---

## Bài tập Thực hành

> Mỗi bài tập dưới đây biên dịch và chạy kiểm chứng trực tiếp với thư viện công khai của [code/ch129/src/main.rs](./code/ch129/src/main.rs).

### Bài tập 1: Mở rộng cặp `(Key, Nonce)` phiên bằng `hkdf_expand_label` và mã hóa xác thực theo lô

Viết hàm `seal_framed_batch(master_secret: &[u8; 32], label: &[u8], aad: &[u8], messages: &[&[u8]]) -> Vec<(Vec<u8>, [u8; 16])>` dùng `TrafficKeys::from_secret` (hoặc dẫn xuất từ `derive_secret_from_hash`) để tạo khóa 32B và IV 12B, sau đó mã hóa tuần tự từng thông điệp với `record_nonce(idx as u64)` và `aead_chacha20_poly1305_encrypt`. Kiểm chứng giải mã lại toàn bộ bằng `aead_chacha20_poly1305_decrypt`.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn seal_framed_batch(
    master_secret: &[u8; 32],
    label: &[u8],
    aad: &[u8],
    messages: &[&[u8]],
) -> Vec<(Vec<u8>, [u8; 16])> {
    let context_hash = sha256(label);
    let sub_secret = derive_secret_from_hash(master_secret, label, &context_hash);
    let keys = TrafficKeys::from_secret(&sub_secret);
    messages
        .iter()
        .enumerate()
        .map(|(i, msg)| {
            let nonce = keys.record_nonce(i as u64);
            aead_chacha20_poly1305_encrypt(&keys.key, &nonce, aad, msg)
        })
        .collect()
}

#[cfg(test)]
mod ex1_tests {
    use super::*;

    #[test]
    fn verify_seal_framed_batch() {
        let master = [0x42u8; 32];
        let msgs = [b"pkt-0".as_slice(), b"pkt-1".as_slice()];
        let sealed = seal_framed_batch(&master, b"batch", b"hdr", &msgs);
        assert_eq!(sealed.len(), 2);

        let sub = derive_secret_from_hash(&master, b"batch", &sha256(b"batch"));
        let keys = TrafficKeys::from_secret(&sub);
        for (i, (ct, tag)) in sealed.iter().enumerate() {
            let dec = aead_chacha20_poly1305_decrypt(&keys.key, &keys.record_nonce(i as u64), b"hdr", ct, tag)
                .unwrap();
            assert_eq!(dec, msgs[i]);
        }
    }
}
```

</details>

### Bài tập 2: Tạo bộ đệm kiểm tra mã xác thực hằng thời gian nhiều khóa

Viết hàm `verify_against_key_ring(ring: &[[u8; 16]], candidate: &[u8; 16]) -> bool` kiểm tra xem `candidate` có khớp ít nhất một khóa trong danh sách `ring` hay không mà **luôn quét toàn bộ danh sách `ring`** (không thoát sớm khi khớp hoặc trượt bằng `ct_eq` và hợp OR các bit kết quả).

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn verify_against_key_ring(ring: &[[u8; 16]], candidate: &[u8; 16]) -> bool {
    let mut matched = 0u8;
    for key in ring {
        let is_eq = u8::from(ct_eq(key, candidate));
        matched |= std::hint::black_box(is_eq);
    }
    matched == 1
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn verify_key_ring_scan() {
        let k1 = [0x11u8; 16];
        let k2 = [0x22u8; 16];
        assert!(verify_against_key_ring(&[k1, k2], &k2));
        assert!(!verify_against_key_ring(&[k1, k2], &[0x33u8; 16]));
    }
}
```

</details>

### Bài tập 3: Bắt tay `X25519` kèm rút khóa phiên bằng `HKDF` hai chiều độc lập

Viết hàm `derive_bidirectional_session_keys(sk_a: &[u8; 32], pk_b: &[u8; 32], transcript: &[u8]) -> Result<([u8; 32], [u8; 32]), CryptoError>` tính `x25519_ecdh`, rút PRK qua `hkdf_extract` với `salt = sha256(transcript)`, rồi dùng `hkdf_expand_label` dẫn xuất hai khóa đối xứng tách biệt `"a to b"` và `"b to a"`. Đảm bảo khi đối tác gửi khóa yếu (`[0u8; 32]`), hàm trả lỗi ngay.

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn derive_bidirectional_session_keys(
    sk_a: &[u8; 32],
    pk_b: &[u8; 32],
    transcript: &[u8],
) -> Result<([u8; 32], [u8; 32]), CryptoError> {
    let shared = x25519_ecdh(sk_a, pk_b)?;
    let salt = sha256(transcript);
    let prk = hkdf_extract(&salt, &shared);
    let ka: [u8; 32] = hkdf_expand_label(&prk, b"a to b", &salt, 32)
        .try_into()
        .expect("32 bytes");
    let kb: [u8; 32] = hkdf_expand_label(&prk, b"b to a", &salt, 32)
        .try_into()
        .expect("32 bytes");
    Ok((ka, kb))
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn verify_bidirectional_session_keys() {
        let sk_a = [0x12u8; 32];
        let sk_b = [0x34u8; 32];
        let pk_a = x25519_public_key(&sk_a);
        let pk_b = x25519_public_key(&sk_b);

        let (k1, k2) = derive_bidirectional_session_keys(&sk_a, &pk_b, b"session-42").unwrap();
        let (k1_peer, k2_peer) = derive_bidirectional_session_keys(&sk_b, &pk_a, b"session-42").unwrap();
        assert_eq!((k1, k2), (k1_peer, k2_peer));
        assert_ne!(k1, k2);
        assert_eq!(
            derive_bidirectional_session_keys(&sk_a, &[0u8; 32], b"session-42"),
            Err(CryptoError::WeakSharedSecret)
        );
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. David Wong — *Real-World Cryptography* (Manning Publications, 2021): tổng quan chuẩn mực về Timing Attack, AEAD, ECDH, HKDF và kiến trúc TLS 1.3 thực chiến.
2. Y. Nir & A. Langley — *RFC 8439: ChaCha20 and Poly1305 for IETF Protocols* (IETF, 2018): đặc tả chính thức và toàn bộ các vector kiểm thử chuẩn.
3. H. Krawczyk & P. Eronen — *RFC 5869: HMAC-based Extract-and-Expand Key Derivation Function (HKDF)* (IETF, 2010).
4. A. Langley, M. Hamburg & S. Turner — *RFC 7748: Elliptic Curves for Security* (IETF, 2016) & Daniel J. Bernstein — *Curve25519: new Diffie-Hellman speed records* (PKC, 2006).
5. E. Rescorla — *RFC 8446: The Transport Layer Security (TLS) Protocol Version 1.3* (IETF, 2018): đặc tả Key Schedule (§7.1), Record Nonce (§5.3) và thông điệp `Finished` (§4.4.4).
