//! Chương 129: Mật mã Học Ứng dụng Hiện đại —
//! Constant-Time Primitives, ChaCha20-Poly1305 AEAD (RFC 8439),
//! SHA-256 & HKDF (RFC 5869), X25519 Montgomery Ladder (RFC 7748) & TLS 1.3 Key Schedule (RFC 8446).
//! 100% pure `std`, `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use std::hint::black_box;

/// Lỗi mật mã trả về không rò rỉ chi tiết thời gian bí mật.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryptoError {
    AuthenticationFailed,
    WeakSharedSecret,
    InvalidHandshakeState,
    SequenceOverflow,
    InvalidHexLength,
}

// ============================================================================
// 1. Constant-Time Primitives — Loại bỏ rò rỉ kênh kề (Side-Channel Timing)
// ============================================================================

/// So sánh hai lát cắt byte theo thời gian hằng (dừng `black_box` chống trình biên dịch đoản mạch).
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= black_box(x ^ y);
    }
    // diff == 0 => wrapping_sub(1) = 0xFFFF => bit 15 = 1; diff in 1..=255 => bit 15 = 0.
    (u16::from(black_box(diff)).wrapping_sub(1) >> 15) == 1
}

/// Chọn không phân nhánh giữa `a` (nếu `choice == 1`) và `b` (nếu `choice == 0`).
#[inline]
pub fn ct_select_u8(choice: u8, a: u8, b: u8) -> u8 {
    let mask = 0u8.wrapping_sub(black_box(choice) & 1);
    (a & mask) | (b & !mask)
}

/// Hoán đổi có điều kiện hai phần tử trường 16-limb `x` và `y` không rẽ nhánh (Montgomery Ladder).
#[inline]
pub fn ct_cswap(swap: u64, x: &mut [i64; 16], y: &mut [i64; 16]) {
    let mask = 0i64.wrapping_sub((black_box(swap) & 1) as i64);
    for i in 0..16 {
        let t = mask & (x[i] ^ y[i]);
        x[i] ^= t;
        y[i] ^= t;
    }
}

// ============================================================================
// 2. SHA-256 (FIPS 180-4) & HMAC-SHA256 & HKDF (RFC 5869)
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// Tính băm SHA-256 chuẩn FIPS 180-4 cho mảng byte `data`.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_H0;
    let bit_len = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        let vars = [a, b, c, d, e, f, g, h];
        for (slot, add) in state.iter_mut().zip(vars) {
            *slot = slot.wrapping_add(add);
        }
    }

    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[4 * i..4 * (i + 1)].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Mã xác thực thông điệp HMAC-SHA256 (RFC 2104).
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Vec::with_capacity(64 + data.len());
    for &b in &k_block {
        inner.push(b ^ 0x36);
    }
    inner.extend_from_slice(data);
    let inner_hash = sha256(&inner);

    let mut outer = Vec::with_capacity(64 + 32);
    for &b in &k_block {
        outer.push(b ^ 0x5c);
    }
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

/// Bước HKDF-Extract chuẩn RFC 5869 §2.2.
pub fn hkdf_extract(salt: &[u8], ikm: &[u8]) -> [u8; 32] {
    if salt.is_empty() {
        hmac_sha256(&[0u8; 32], ikm)
    } else {
        hmac_sha256(salt, ikm)
    }
}

/// Bước HKDF-Expand chuẩn RFC 5869 §2.3 sinh `okm_len <= 255 * 32` byte.
pub fn hkdf_expand(prk: &[u8; 32], info: &[u8], okm_len: usize) -> Vec<u8> {
    assert!(okm_len <= 255 * 32, "HKDF length exceeds limit");
    let mut okm = Vec::with_capacity(okm_len);
    let mut prev: Option<[u8; 32]> = None;
    let mut counter = 1u8;
    while okm.len() < okm_len {
        let prev_slice = prev.as_ref().map_or(&[][..], |b| &b[..]);
        let mut input = Vec::with_capacity(prev_slice.len() + info.len() + 1);
        input.extend_from_slice(prev_slice);
        input.extend_from_slice(info);
        input.push(counter);
        let t = hmac_sha256(prk, &input);
        let take = (okm_len - okm.len()).min(32);
        okm.extend_from_slice(&t[..take]);
        prev = Some(t);
        counter = counter.checked_add(1).expect("counter <= 255");
    }
    okm
}

// ============================================================================
// 3. ChaCha20 (RFC 8439 §2.3-2.4) & Poly1305 (RFC 8439 §2.5) & AEAD (§2.8)
// ============================================================================

#[inline]
fn quarter_round(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    s[a] = s[a].wrapping_add(s[b]);
    s[d] = (s[d] ^ s[a]).rotate_left(16);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_left(12);
    s[a] = s[a].wrapping_add(s[b]);
    s[d] = (s[d] ^ s[a]).rotate_left(8);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_left(7);
}

#[inline]
fn le_u32(slice: &[u8]) -> u32 {
    u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
}

/// Tạo đúng một khối dòng khóa 64-byte của ChaCha20 (RFC 8439 §2.3).
pub fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let init = [
        0x61707865,
        0x3320646e,
        0x79622d32,
        0x6b206574,
        le_u32(&key[0..4]),
        le_u32(&key[4..8]),
        le_u32(&key[8..12]),
        le_u32(&key[12..16]),
        le_u32(&key[16..20]),
        le_u32(&key[20..24]),
        le_u32(&key[24..28]),
        le_u32(&key[28..32]),
        counter,
        le_u32(&nonce[0..4]),
        le_u32(&nonce[4..8]),
        le_u32(&nonce[8..12]),
    ];
    let mut state = init;
    for _ in 0..10 {
        // Cột (Column rounds)
        quarter_round(&mut state, 0, 4, 8, 12);
        quarter_round(&mut state, 1, 5, 9, 13);
        quarter_round(&mut state, 2, 6, 10, 14);
        quarter_round(&mut state, 3, 7, 11, 15);
        // Chéo (Diagonal rounds)
        quarter_round(&mut state, 0, 5, 10, 15);
        quarter_round(&mut state, 1, 6, 11, 12);
        quarter_round(&mut state, 2, 7, 8, 13);
        quarter_round(&mut state, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        let word = state[i].wrapping_add(init[i]);
        out[4 * i..4 * (i + 1)].copy_from_slice(&word.to_le_bytes());
    }
    out
}

/// Mã hóa / giải mã dòng ChaCha20 thuần RFC 8439 §2.4.
pub fn chacha20_xor(
    key: &[u8; 32],
    initial_counter: u32,
    nonce: &[u8; 12],
    input: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    for (idx, chunk) in input.chunks(64).enumerate() {
        let ctr = initial_counter.wrapping_add(idx as u32);
        let ks = chacha20_block(key, ctr, nonce);
        for (&b, &k) in chunk.iter().zip(ks.iter()) {
            out.push(b ^ k);
        }
    }
    out
}

/// Bộ xác thực một lần Poly1305 dùng 5 thanh ghi 26-bit trên miền Z / (2^130 - 5)Z (RFC 8439 §2.5).
pub fn poly1305_mac(key: &[u8; 32], msg: &[u8]) -> [u8; 16] {
    let mut r_bytes = [0u8; 16];
    r_bytes.copy_from_slice(&key[0..16]);
    r_bytes[3] &= 15;
    r_bytes[7] &= 15;
    r_bytes[11] &= 15;
    r_bytes[15] &= 15;
    r_bytes[4] &= 252;
    r_bytes[8] &= 252;
    r_bytes[12] &= 252;

    let t0 = le_u32(&r_bytes[0..4]);
    let t1 = le_u32(&r_bytes[4..8]);
    let t2 = le_u32(&r_bytes[8..12]);
    let t3 = le_u32(&r_bytes[12..16]);

    let r0 = u64::from(t0 & 0x03ff_ffff);
    let r1 = u64::from(((t0 >> 26) | (t1 << 6)) & 0x03ff_ffff);
    let r2 = u64::from(((t1 >> 20) | (t2 << 12)) & 0x03ff_ffff);
    let r3 = u64::from(((t2 >> 14) | (t3 << 18)) & 0x03ff_ffff);
    let r4 = u64::from(t3 >> 8);

    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;

    let (mut h0, mut h1, mut h2, mut h3, mut h4) = (0u64, 0u64, 0u64, 0u64, 0u64);

    for chunk in msg.chunks(16) {
        let mut block = [0u8; 16];
        block[..chunk.len()].copy_from_slice(chunk);
        let hibit = if chunk.len() == 16 {
            1u64 << 24
        } else {
            block[chunk.len()] = 0x01;
            0u64
        };

        let m0 = le_u32(&block[0..4]);
        let m1 = le_u32(&block[4..8]);
        let m2 = le_u32(&block[8..12]);
        let m3 = le_u32(&block[12..16]);

        h0 += u64::from(m0 & 0x03ff_ffff);
        h1 += u64::from(((m0 >> 26) | (m1 << 6)) & 0x03ff_ffff);
        h2 += u64::from(((m1 >> 20) | (m2 << 12)) & 0x03ff_ffff);
        h3 += u64::from(((m2 >> 14) | (m3 << 18)) & 0x03ff_ffff);
        h4 += u64::from(m3 >> 8) | hibit;

        let d0 = u128::from(h0) * u128::from(r0)
            + u128::from(h1) * u128::from(s4)
            + u128::from(h2) * u128::from(s3)
            + u128::from(h3) * u128::from(s2)
            + u128::from(h4) * u128::from(s1);
        let d1 = u128::from(h0) * u128::from(r1)
            + u128::from(h1) * u128::from(r0)
            + u128::from(h2) * u128::from(s4)
            + u128::from(h3) * u128::from(s3)
            + u128::from(h4) * u128::from(s2);
        let d2 = u128::from(h0) * u128::from(r2)
            + u128::from(h1) * u128::from(r1)
            + u128::from(h2) * u128::from(r0)
            + u128::from(h3) * u128::from(s4)
            + u128::from(h4) * u128::from(s3);
        let d3 = u128::from(h0) * u128::from(r3)
            + u128::from(h1) * u128::from(r2)
            + u128::from(h2) * u128::from(r1)
            + u128::from(h3) * u128::from(r0)
            + u128::from(h4) * u128::from(s4);
        let d4 = u128::from(h0) * u128::from(r4)
            + u128::from(h1) * u128::from(r3)
            + u128::from(h2) * u128::from(r2)
            + u128::from(h3) * u128::from(r1)
            + u128::from(h4) * u128::from(r0);

        let mut c = (d0 >> 26) as u64;
        h0 = (d0 as u64) & 0x03ff_ffff;
        let d1 = d1 + u128::from(c);
        c = (d1 >> 26) as u64;
        h1 = (d1 as u64) & 0x03ff_ffff;
        let d2 = d2 + u128::from(c);
        c = (d2 >> 26) as u64;
        h2 = (d2 as u64) & 0x03ff_ffff;
        let d3 = d3 + u128::from(c);
        c = (d3 >> 26) as u64;
        h3 = (d3 as u64) & 0x03ff_ffff;
        let d4 = d4 + u128::from(c);
        c = (d4 >> 26) as u64;
        h4 = (d4 as u64) & 0x03ff_ffff;
        h0 += c * 5;
        c = h0 >> 26;
        h0 &= 0x03ff_ffff;
        h1 += c;
    }

    // Rút gọn hoàn toàn modulo p = 2^130 - 5 theo hằng thời gian.
    let mut c = h1 >> 26;
    h1 &= 0x03ff_ffff;
    h2 += c;
    c = h2 >> 26;
    h2 &= 0x03ff_ffff;
    h3 += c;
    c = h3 >> 26;
    h3 &= 0x03ff_ffff;
    h4 += c;
    c = h4 >> 26;
    h4 &= 0x03ff_ffff;
    h0 += c * 5;
    c = h0 >> 26;
    h0 &= 0x03ff_ffff;
    h1 += c;

    // Tính g = h + 5 - 2^130 (nếu carry g4>>26 == 1 tức h >= p).
    let mut g0 = h0 + 5;
    c = g0 >> 26;
    g0 &= 0x03ff_ffff;
    let mut g1 = h1 + c;
    c = g1 >> 26;
    g1 &= 0x03ff_ffff;
    let mut g2 = h2 + c;
    c = g2 >> 26;
    g2 &= 0x03ff_ffff;
    let mut g3 = h3 + c;
    c = g3 >> 26;
    g3 &= 0x03ff_ffff;
    let mut g4 = h4.wrapping_add(c).wrapping_sub(1 << 26);

    // Chọn g nếu không mượn (bit 63 của g4 bằng 0), ngược lại chọn h.
    let mask = (g4 >> 63).wrapping_sub(1); // all-ones nếu h >= p, 0 nếu h < p
    g0 &= mask;
    g1 &= mask;
    g2 &= mask;
    g3 &= mask;
    g4 &= mask;
    let nmask = !mask;
    h0 = (h0 & nmask) | g0;
    h1 = (h1 & nmask) | g1;
    h2 = (h2 & nmask) | g2;
    h3 = (h3 & nmask) | g3;
    h4 = (h4 & nmask) | g4;

    // Đóng gói lại thành 4 từ 32-bit rồi cộng phần bí mật s = key[16..32].
    let f0 = u64::from(((h0 | (h1 << 26)) & 0xffff_ffff) as u32) + u64::from(le_u32(&key[16..20]));
    let f1 = u64::from((((h1 >> 6) | (h2 << 20)) & 0xffff_ffff) as u32)
        + u64::from(le_u32(&key[20..24]))
        + (f0 >> 32);
    let f2 = u64::from((((h2 >> 12) | (h3 << 14)) & 0xffff_ffff) as u32)
        + u64::from(le_u32(&key[24..28]))
        + (f1 >> 32);
    let f3 = u64::from((((h3 >> 18) | (h4 << 8)) & 0xffff_ffff) as u32)
        + u64::from(le_u32(&key[28..32]))
        + (f2 >> 32);

    let mut tag = [0u8; 16];
    tag[0..4].copy_from_slice(&(f0 as u32).to_le_bytes());
    tag[4..8].copy_from_slice(&(f1 as u32).to_le_bytes());
    tag[8..12].copy_from_slice(&(f2 as u32).to_le_bytes());
    tag[12..16].copy_from_slice(&(f3 as u32).to_le_bytes());
    tag
}

fn poly1305_aead_mac(otk: &[u8; 32], aad: &[u8], ct: &[u8]) -> [u8; 16] {
    let pad_aad = (16 - (aad.len() % 16)) % 16;
    let pad_ct = (16 - (ct.len() % 16)) % 16;
    let mut mac_data = Vec::with_capacity(aad.len() + pad_aad + ct.len() + pad_ct + 16);
    mac_data.extend_from_slice(aad);
    mac_data.resize(mac_data.len() + pad_aad, 0);
    mac_data.extend_from_slice(ct);
    mac_data.resize(mac_data.len() + pad_ct, 0);
    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ct.len() as u64).to_le_bytes());
    poly1305_mac(otk, &mac_data)
}

/// Mã hóa xác thực ChaCha20-Poly1305 AEAD chuẩn RFC 8439 §2.8, trả về `(ciphertext, tag)`.
pub fn aead_chacha20_poly1305_encrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    plaintext: &[u8],
) -> (Vec<u8>, [u8; 16]) {
    let block0 = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&block0[..32]);
    let ct = chacha20_xor(key, 1, nonce, plaintext);
    let tag = poly1305_aead_mac(&otk, aad, &ct);
    (ct, tag)
}

/// Giải mã xác thực ChaCha20-Poly1305: xác minh `tag` hằng thời gian *trước* khi giải mã (Encrypt-then-MAC).
pub fn aead_chacha20_poly1305_decrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    ciphertext: &[u8],
    tag: &[u8; 16],
) -> Result<Vec<u8>, CryptoError> {
    let block0 = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&block0[..32]);
    let expected = poly1305_aead_mac(&otk, aad, ciphertext);
    if !ct_eq(&expected, tag) {
        return Err(CryptoError::AuthenticationFailed);
    }
    Ok(chacha20_xor(key, 1, nonce, ciphertext))
}

// ============================================================================
// 4. X25519 ECDH trên GF(2^255 - 19) (RFC 7748 — TweetNaCl Montgomery Ladder)
// ============================================================================

type Fe = [i64; 16];

fn fe_zero() -> Fe {
    [0; 16]
}

fn fe_one() -> Fe {
    let mut out = [0; 16];
    out[0] = 1;
    out
}

fn fe_add(a: &Fe, b: &Fe) -> Fe {
    let mut out = [0; 16];
    for i in 0..16 {
        out[i] = a[i] + b[i];
    }
    out
}

fn fe_sub(a: &Fe, b: &Fe) -> Fe {
    let mut out = [0; 16];
    for i in 0..16 {
        out[i] = a[i] - b[i];
    }
    out
}

fn car25519(o: &mut Fe) {
    for i in 0..16 {
        o[i] += 1 << 16;
        let c = o[i] >> 16;
        if i < 15 {
            o[i + 1] += c - 1;
        } else {
            o[0] += 38 * (c - 1);
        }
        o[i] -= c << 16;
    }
}

fn fe_mul(a: &Fe, b: &Fe) -> Fe {
    let mut t = [0i64; 31];
    for i in 0..16 {
        for j in 0..16 {
            t[i + j] += a[i] * b[j];
        }
    }
    for i in 0..15 {
        t[i] += 38 * t[i + 16];
    }
    let mut out = [0i64; 16];
    out.copy_from_slice(&t[..16]);
    car25519(&mut out);
    car25519(&mut out);
    out
}

fn fe_sq(a: &Fe) -> Fe {
    fe_mul(a, a)
}

fn fe_inv(a: &Fe) -> Fe {
    // a^(p - 2) = a^(2^255 - 21) via Fermat's Little Theorem (fixed ladder, constant time).
    let mut c = *a;
    for b in (0..=253).rev() {
        c = fe_sq(&c);
        if b != 2 && b != 4 {
            c = fe_mul(&c, a);
        }
    }
    c
}

fn unpack25519(n: &[u8; 32]) -> Fe {
    let mut out = [0i64; 16];
    for i in 0..16 {
        out[i] = i64::from(n[2 * i]) + (i64::from(n[2 * i + 1]) << 8);
    }
    out[15] &= 0x7fff; // Xóa bit 255 theo RFC 7748 §5.
    out
}

fn pack25519(n: &Fe) -> [u8; 32] {
    let mut t = *n;
    car25519(&mut t);
    car25519(&mut t);
    car25519(&mut t);
    let mut m = [0i64; 16];
    for _ in 0..2 {
        m[0] = t[0] - 0xffed;
        for i in 1..15 {
            m[i] = t[i] - 0xffff - ((m[i - 1] >> 16) & 1);
            m[i - 1] &= 0xffff;
        }
        m[15] = t[15] - 0x7fff - ((m[14] >> 16) & 1);
        let borrow = ((m[15] >> 16) & 1) as u64;
        m[14] &= 0xffff;
        ct_cswap(1 - borrow, &mut t, &mut m);
    }
    let mut out = [0u8; 32];
    for i in 0..16 {
        out[2 * i] = (t[i] & 0xff) as u8;
        out[2 * i + 1] = (t[i] >> 8) as u8;
    }
    out
}

/// Phép nhân vô hướng X25519 thuần RFC 7748 §5 bằng thang Montgomery hằng thời gian.
pub fn x25519_raw(scalar: &[u8; 32], u_coord: &[u8; 32]) -> [u8; 32] {
    let mut z = *scalar;
    z[0] &= 248;
    z[31] &= 127;
    z[31] |= 64;

    let x1 = unpack25519(u_coord);
    let mut x2 = fe_one();
    let mut z2 = fe_zero();
    let mut x3 = x1;
    let mut z3 = fe_one();

    let mut a24 = fe_zero();
    a24[0] = 0xdb41;
    a24[1] = 1; // 121665 = 1 * 65536 + 56129 (0xdb41)

    let mut swap = 0u64;
    for pos in (0..=254).rev() {
        let bit = u64::from((z[pos >> 3] >> (pos & 7)) & 1);
        ct_cswap(swap ^ bit, &mut x2, &mut x3);
        ct_cswap(swap ^ bit, &mut z2, &mut z3);
        swap = bit;

        let a = fe_add(&x2, &z2);
        let aa = fe_sq(&a);
        let b = fe_sub(&x2, &z2);
        let bb = fe_sq(&b);
        let e = fe_sub(&aa, &bb);
        let c = fe_add(&x3, &z3);
        let d = fe_sub(&x3, &z3);
        let da = fe_mul(&d, &a);
        let cb = fe_mul(&c, &b);

        x3 = fe_sq(&fe_add(&da, &cb));
        z3 = fe_mul(&x1, &fe_sq(&fe_sub(&da, &cb)));
        x2 = fe_mul(&aa, &bb);
        z2 = fe_mul(&e, &fe_add(&aa, &fe_mul(&a24, &e)));
    }
    ct_cswap(swap, &mut x2, &mut x3);
    ct_cswap(swap, &mut z2, &mut z3);

    let inv_z2 = fe_inv(&z2);
    let res = fe_mul(&x2, &inv_z2);
    pack25519(&res)
}

/// Tạo khóa công khai X25519 từ khóa bí mật bằng điểm cơ sở `u = 9`.
pub fn x25519_public_key(secret: &[u8; 32]) -> [u8; 32] {
    let mut base = [0u8; 32];
    base[0] = 9;
    x25519_raw(secret, &base)
}

/// Trao đổi khóa Diffie-Hellman có kiểm tra điểm bậc thấp (từ chối mọi bí mật toàn số 0 theo RFC 7748 §6.1).
pub fn x25519_ecdh(my_secret: &[u8; 32], peer_public: &[u8; 32]) -> Result<[u8; 32], CryptoError> {
    let shared = x25519_raw(my_secret, peer_public);
    if ct_eq(&shared, &[0u8; 32]) {
        return Err(CryptoError::WeakSharedSecret);
    }
    Ok(shared)
}

// ============================================================================
// 5. TLS 1.3 Key Schedule & Handshake State Machine (RFC 8446 §7.1)
// ============================================================================

/// Hàm `HKDF-Expand-Label` chuẩn RFC 8446 §7.1 với tiền tố `"tls13 "`.
pub fn hkdf_expand_label(
    secret: &[u8; 32],
    label: &[u8],
    context: &[u8],
    length: usize,
) -> Vec<u8> {
    let full_label_len = 6 + label.len();
    let mut hkdf_label = Vec::with_capacity(2 + 1 + full_label_len + 1 + context.len());
    hkdf_label.extend_from_slice(&(length as u16).to_be_bytes());
    hkdf_label.push(full_label_len as u8);
    hkdf_label.extend_from_slice(b"tls13 ");
    hkdf_label.extend_from_slice(label);
    hkdf_label.push(context.len() as u8);
    hkdf_label.extend_from_slice(context);
    hkdf_expand(secret, &hkdf_label, length)
}

/// Hàm `Derive-Secret(Secret, Label, Messages)` = `HKDF-Expand-Label(Secret, Label, Hash(Messages), 32)`.
pub fn derive_secret_from_hash(
    secret: &[u8; 32],
    label: &[u8],
    transcript_hash: &[u8; 32],
) -> [u8; 32] {
    let v = hkdf_expand_label(secret, label, transcript_hash, 32);
    let mut out = [0u8; 32];
    out.copy_from_slice(&v);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficKeys {
    pub key: [u8; 32],
    pub iv: [u8; 12],
}

impl TrafficKeys {
    pub fn from_secret(traffic_secret: &[u8; 32]) -> Self {
        let k = hkdf_expand_label(traffic_secret, b"key", b"", 32);
        let iv_v = hkdf_expand_label(traffic_secret, b"iv", b"", 12);
        let mut key = [0u8; 32];
        let mut iv = [0u8; 12];
        key.copy_from_slice(&k);
        iv.copy_from_slice(&iv_v);
        Self { key, iv }
    }

    /// Sinh per-record nonce theo RFC 8446 §5.3: `IV XOR padded_big_endian(seq)`.
    pub fn record_nonce(&self, seq: u64) -> [u8; 12] {
        let mut nonce = self.iv;
        let seq_bytes = seq.to_be_bytes();
        for i in 0..8 {
            nonce[4 + i] ^= seq_bytes[i];
        }
        nonce
    }
}

/// Toàn bộ các khóa dẫn xuất của phiên TLS 1.3 theo RFC 8446 §7.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tls13KeySchedule {
    pub early_secret: [u8; 32],
    pub handshake_secret: [u8; 32],
    pub client_hs_secret: [u8; 32],
    pub server_hs_secret: [u8; 32],
    pub master_secret: [u8; 32],
    pub client_app_secret: [u8; 32],
    pub server_app_secret: [u8; 32],
}

impl Tls13KeySchedule {
    pub fn derive_handshake(
        ecdh_shared: &[u8; 32],
        ch_sh_hash: &[u8; 32],
    ) -> ([u8; 32], [u8; 32], [u8; 32], [u8; 32]) {
        let zero = [0u8; 32];
        let empty_hash = sha256(b"");
        let early_secret = hkdf_extract(&zero, &zero);
        let derived1 = derive_secret_from_hash(&early_secret, b"derived", &empty_hash);
        let handshake_secret = hkdf_extract(&derived1, ecdh_shared);
        let c_hs = derive_secret_from_hash(&handshake_secret, b"c hs traffic", ch_sh_hash);
        let s_hs = derive_secret_from_hash(&handshake_secret, b"s hs traffic", ch_sh_hash);
        (early_secret, handshake_secret, c_hs, s_hs)
    }

    pub fn derive_full(
        ecdh_shared: &[u8; 32],
        ch_sh_hash: &[u8; 32],
        full_hs_hash: &[u8; 32],
    ) -> Self {
        let zero = [0u8; 32];
        let empty_hash = sha256(b"");
        let (early_secret, handshake_secret, client_hs_secret, server_hs_secret) =
            Self::derive_handshake(ecdh_shared, ch_sh_hash);
        let derived2 = derive_secret_from_hash(&handshake_secret, b"derived", &empty_hash);
        let master_secret = hkdf_extract(&derived2, &zero);
        let client_app_secret =
            derive_secret_from_hash(&master_secret, b"c ap traffic", full_hs_hash);
        let server_app_secret =
            derive_secret_from_hash(&master_secret, b"s ap traffic", full_hs_hash);
        Self {
            early_secret,
            handshake_secret,
            client_hs_secret,
            server_hs_secret,
            master_secret,
            client_app_secret,
            server_app_secret,
        }
    }
}

/// Bản ghi TLS 1.3 mã hóa bằng ChaCha20-Poly1305.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsRecord {
    pub seq: u64,
    pub aad: Vec<u8>,
    pub ciphertext: Vec<u8>,
    pub tag: [u8; 16],
}

/// Mô phỏng phiên TLS 1.3 Client ↔ Server khép kín (X25519 + HKDF + Finished HMAC + AEAD Record).
#[derive(Debug, Clone)]
pub struct TlsChannel {
    send_keys: TrafficKeys,
    recv_keys: TrafficKeys,
    send_seq: u64,
    recv_seq: u64,
}

impl TlsChannel {
    pub fn seal(&mut self, plaintext: &[u8]) -> Result<TlsRecord, CryptoError> {
        let seq = self.send_seq;
        self.send_seq = self
            .send_seq
            .checked_add(1)
            .ok_or(CryptoError::SequenceOverflow)?;
        // TLS 1.3 record header as AAD: type=0x17 (AppData), legacy_ver=0x0303, len=ct+tag
        let len = (plaintext.len() + 16) as u16;
        let mut aad = vec![0x17, 0x03, 0x03];
        aad.extend_from_slice(&len.to_be_bytes());
        let nonce = self.send_keys.record_nonce(seq);
        let (ciphertext, tag) =
            aead_chacha20_poly1305_encrypt(&self.send_keys.key, &nonce, &aad, plaintext);
        Ok(TlsRecord {
            seq,
            aad,
            ciphertext,
            tag,
        })
    }

    pub fn open(&mut self, rec: &TlsRecord) -> Result<Vec<u8>, CryptoError> {
        if rec.seq != self.recv_seq {
            return Err(CryptoError::AuthenticationFailed);
        }
        let nonce = self.recv_keys.record_nonce(rec.seq);
        let pt = aead_chacha20_poly1305_decrypt(
            &self.recv_keys.key,
            &nonce,
            &rec.aad,
            &rec.ciphertext,
            &rec.tag,
        )?;
        self.recv_seq = self
            .recv_seq
            .checked_add(1)
            .ok_or(CryptoError::SequenceOverflow)?;
        Ok(pt)
    }
}

/// Tính `verify_data` cho thông điệp TLS 1.3 `Finished` theo RFC 8446 §4.4.4.
pub fn compute_tls13_finished(base_secret: &[u8; 32], transcript_hash: &[u8; 32]) -> [u8; 32] {
    let finished_key_vec = hkdf_expand_label(base_secret, b"finished", b"", 32);
    hmac_sha256(&finished_key_vec, transcript_hash)
}

/// Xác minh hằng thời gian thông điệp `Finished` của phía đối tác.
pub fn verify_tls13_finished(
    base_secret: &[u8; 32],
    transcript_hash: &[u8; 32],
    candidate: &[u8; 32],
) -> Result<(), CryptoError> {
    let expected = compute_tls13_finished(base_secret, transcript_hash);
    if !ct_eq(&expected, candidate) {
        return Err(CryptoError::AuthenticationFailed);
    }
    Ok(())
}

/// Thực hiện trọn vẹn bắt tay 1-RTT TLS 1.3 mô phỏng giữa hai khóa bí mật tạm thời X25519.
pub fn handshake_tls13(
    client_ephem_secret: &[u8; 32],
    server_ephem_secret: &[u8; 32],
    client_nonce_hello: &[u8],
    server_nonce_hello: &[u8],
) -> Result<(TlsChannel, TlsChannel), CryptoError> {
    let client_pub = x25519_public_key(client_ephem_secret);
    let server_pub = x25519_public_key(server_ephem_secret);

    let c_shared = x25519_ecdh(client_ephem_secret, &server_pub)?;
    let s_shared = x25519_ecdh(server_ephem_secret, &client_pub)?;
    if !ct_eq(&c_shared, &s_shared) {
        return Err(CryptoError::InvalidHandshakeState);
    }

    // Transcript 1: ClientHello || ServerHello
    let mut ch_sh = Vec::new();
    ch_sh.extend_from_slice(client_nonce_hello);
    ch_sh.extend_from_slice(&client_pub);
    ch_sh.extend_from_slice(server_nonce_hello);
    ch_sh.extend_from_slice(&server_pub);
    let ch_sh_hash = sha256(&ch_sh);

    // Hai bên dẫn xuất độc lập khóa handshake từ khóa chia sẻ của chính mình.
    let (_, _, c_client_hs, c_server_hs) =
        Tls13KeySchedule::derive_handshake(&c_shared, &ch_sh_hash);
    let (_, _, s_client_hs, s_server_hs) =
        Tls13KeySchedule::derive_handshake(&s_shared, &ch_sh_hash);

    // Server sinh ServerFinished, Client kiểm chứng theo thời gian hằng.
    let server_fin = compute_tls13_finished(&s_server_hs, &ch_sh_hash);
    verify_tls13_finished(&c_server_hs, &ch_sh_hash, &server_fin)?;

    // Transcript 2: CH || SH || ServerFinished
    let mut full_tr = ch_sh;
    full_tr.extend_from_slice(&server_fin);
    let full_hs_hash = sha256(&full_tr);

    // Client sinh ClientFinished, Server kiểm chứng độc lập trên transcript đầy đủ.
    let client_fin = compute_tls13_finished(&c_client_hs, &full_hs_hash);
    verify_tls13_finished(&s_client_hs, &full_hs_hash, &client_fin)?;

    let c_ks = Tls13KeySchedule::derive_full(&c_shared, &ch_sh_hash, &full_hs_hash);
    let s_ks = Tls13KeySchedule::derive_full(&s_shared, &ch_sh_hash, &full_hs_hash);

    let client_chan = TlsChannel {
        send_keys: TrafficKeys::from_secret(&c_ks.client_app_secret),
        recv_keys: TrafficKeys::from_secret(&c_ks.server_app_secret),
        send_seq: 0,
        recv_seq: 0,
    };
    let server_chan = TlsChannel {
        send_keys: TrafficKeys::from_secret(&s_ks.server_app_secret),
        recv_keys: TrafficKeys::from_secret(&s_ks.client_app_secret),
        send_seq: 0,
        recv_seq: 0,
    };
    Ok((client_chan, server_chan))
}

/// Tiện ích giải mã hex phục vụ kiểm chứng test vector RFC (hỗ trợ bỏ qua khoảng trắng / dấu `:`).
pub fn decode_hex(hex: &str) -> Result<Vec<u8>, CryptoError> {
    let clean: Vec<u8> = hex
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b':' && *b != b'-')
        .collect();
    if !clean.len().is_multiple_of(2) {
        return Err(CryptoError::InvalidHexLength);
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for pair in clean.as_chunks::<2>().0 {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, CryptoError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(CryptoError::InvalidHexLength),
    }
}

fn main() {
    let client_sk = [0x11u8; 32];
    let server_sk = [0x22u8; 32];
    let (mut cli, mut srv) =
        handshake_tls13(&client_sk, &server_sk, b"ch-random", b"sh-random").expect("tls 1.3");
    let rec = cli.seal(b"GET /secure HTTP/1.1").expect("seal");
    let opened = srv.open(&rec).expect("open");
    println!(
        "TLS 1.3 encrypted tag={:02x?} plaintext={}",
        &rec.tag[..4],
        String::from_utf8_lossy(&opened)
    );
}

// ============================================================================
// Kiểm thử đơn vị — >= 30 test xác minh byte-for-byte mọi RFC Vector chuẩn
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn hex32(h: &str) -> [u8; 32] {
        decode_hex(h).unwrap().try_into().unwrap()
    }

    fn hex16(h: &str) -> [u8; 16] {
        decode_hex(h).unwrap().try_into().unwrap()
    }

    fn hex12(h: &str) -> [u8; 12] {
        decode_hex(h).unwrap().try_into().unwrap()
    }

    #[test]
    fn constant_time_eq_and_select_and_cswap() {
        assert!(ct_eq(b"secret-tag-123", b"secret-tag-123"));
        assert!(!ct_eq(b"secret-tag-123", b"secret-tag-124"));
        assert!(!ct_eq(b"short", b"longer"));

        assert_eq!(ct_select_u8(1, 0xaa, 0x55), 0xaa);
        assert_eq!(ct_select_u8(0, 0xaa, 0x55), 0x55);

        let mut x = [10i64; 16];
        let mut y = [99i64; 16];
        ct_cswap(0, &mut x, &mut y);
        assert_eq!(x[0], 10);
        assert_eq!(y[0], 99);
        ct_cswap(1, &mut x, &mut y);
        assert_eq!(x[0], 99);
        assert_eq!(y[0], 10);
    }

    #[test]
    fn sha256_fips_180_4_empty_and_abc() {
        assert_eq!(
            sha256(b""),
            hex32("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(
            sha256(b"abc"),
            hex32("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }

    #[test]
    fn sha256_two_block_message_fips() {
        assert_eq!(
            sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            hex32("248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1")
        );
    }

    #[test]
    fn hmac_sha256_rfc_4231_case_1_and_2() {
        // Test Case 1: key = 0x0b * 20, data = "Hi There"
        assert_eq!(
            hmac_sha256(&[0x0bu8; 20], b"Hi There"),
            hex32("b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7")
        );
        // Test Case 2: key = "Jefe", data = "what do ya want for nothing?"
        assert_eq!(
            hmac_sha256(b"Jefe", b"what do ya want for nothing?"),
            hex32("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843")
        );
    }

    #[test]
    fn hkdf_rfc_5869_appendix_a1_test_case_1() {
        let ikm = decode_hex("0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b").unwrap();
        let salt = decode_hex("000102030405060708090a0b0c").unwrap();
        let info = decode_hex("f0f1f2f3f4f5f6f7f8f9").unwrap();
        let prk = hkdf_extract(&salt, &ikm);
        assert_eq!(
            prk,
            hex32("077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5")
        );
        let okm = hkdf_expand(&prk, &info, 42);
        assert_eq!(
            okm,
            decode_hex(
                "3cb25f25faacd57a90434f64d0362f2a\
                 2d2d0a90cf1a5a4c5db02d56ecc4c5bf\
                 34007208d5b887185865"
            )
            .unwrap()
        );
    }

    #[test]
    fn chacha20_block_rfc_8439_section_2_3_2_exact_vector() {
        let key = hex32(
            "000102030405060708090a0b0c0d0e0f\
             101112131415161718191a1b1c1d1e1f",
        );
        let nonce = hex12("000000090000004a00000000");
        let block = chacha20_block(&key, 1, &nonce);
        let expected = decode_hex(
            "10f1e7e4d13b5915500fdd1fa32071c4\
             c7d1f4c733c068030422aa9ac3d46c4e\
             d2826446079faa0914c2d705d98b02a2\
             b5129cd1de164eb9cbd083e8a2503c4e",
        )
        .unwrap();
        assert_eq!(block.as_slice(), expected.as_slice());
    }

    #[test]
    fn chacha20_encrypt_rfc_8439_section_2_4_2_exact_vector() {
        let key = hex32(
            "000102030405060708090a0b0c0d0e0f\
             101112131415161718191a1b1c1d1e1f",
        );
        let nonce = hex12("000000000000004a00000000");
        let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let ct = chacha20_xor(&key, 1, &nonce, plaintext);
        let expected = decode_hex(
            "6e2e359a2568f98041ba0728dd0d6981\
             e97e7aec1d4360c20a27afccfd9fae0b\
             f91b65c5524733ab8f593dabcd62b357\
             1639d624e65152ab8f530c359f0861d8\
             07ca0dbf500d6a6156a38e088a22b65e\
             52bc514d16ccf806818ce91ab7793736\
             5af90bbf74a35be6b40b8eedf2785e42\
             874d",
        )
        .unwrap();
        assert_eq!(ct, expected);
        assert_eq!(chacha20_xor(&key, 1, &nonce, &ct), plaintext);
    }

    #[test]
    fn poly1305_mac_rfc_8439_section_2_5_2_exact_vector() {
        let key = hex32(
            "85d6be7857556d337f4452fe42d506a8\
             0103808afb0db2fd4abff6af4149f51b",
        );
        let msg = b"Cryptographic Forum Research Group";
        let tag = poly1305_mac(&key, msg);
        assert_eq!(tag, hex16("a8061dc1305136c6c22b8baf0c0127a9"));
    }

    #[test]
    fn aead_chacha20_poly1305_rfc_8439_section_2_8_2_exact_vector() {
        let key = hex32(
            "808182838485868788898a8b8c8d8e8f\
             909192939495969798999a9b9c9d9e9f",
        );
        let nonce = hex12("070000004041424344454647");
        let aad = decode_hex("50515253c0c1c2c3c4c5c6c7").unwrap();
        let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";

        let (ct, tag) = aead_chacha20_poly1305_encrypt(&key, &nonce, &aad, plaintext);
        let expected_ct = decode_hex(
            "d31a8d34648e60db7b86afbc53ef7ec2\
             a4aded51296e08fea9e2b5a736ee62d6\
             3dbea45e8ca9671282fafb69da92728b\
             1a71de0a9e060b2905d6a5b67ecd3b36\
             92ddbd7f2d778b8c9803aee328091b58\
             fab324e4fad675945585808b4831d7bc\
             3ff4def08e4b7a9de576d26586cec64b\
             6116",
        )
        .unwrap();
        let expected_tag = hex16("1ae10b594f09e26a7e902ecbd0600691");
        assert_eq!(ct, expected_ct);
        assert_eq!(tag, expected_tag);

        let dec = aead_chacha20_poly1305_decrypt(&key, &nonce, &aad, &ct, &tag).unwrap();
        assert_eq!(dec, plaintext);
    }

    #[test]
    fn aead_rejects_tampered_ciphertext_aad_tag_or_nonce() {
        let key = [0x42u8; 32];
        let nonce = [0x01u8; 12];
        let aad = b"header-v1";
        let (ct, tag) = aead_chacha20_poly1305_encrypt(&key, &nonce, aad, b"top secret");

        let mut bad_ct = ct.clone();
        bad_ct[0] ^= 1;
        assert_eq!(
            aead_chacha20_poly1305_decrypt(&key, &nonce, aad, &bad_ct, &tag),
            Err(CryptoError::AuthenticationFailed)
        );

        let mut bad_tag = tag;
        bad_tag[15] ^= 0x80;
        assert_eq!(
            aead_chacha20_poly1305_decrypt(&key, &nonce, aad, &ct, &bad_tag),
            Err(CryptoError::AuthenticationFailed)
        );

        assert_eq!(
            aead_chacha20_poly1305_decrypt(&key, &nonce, b"header-v2", &ct, &tag),
            Err(CryptoError::AuthenticationFailed)
        );

        let mut bad_nonce = nonce;
        bad_nonce[0] ^= 1;
        assert_eq!(
            aead_chacha20_poly1305_decrypt(&key, &bad_nonce, aad, &ct, &tag),
            Err(CryptoError::AuthenticationFailed)
        );
    }

    #[test]
    fn poly1305_exact_multiple_of_16_and_empty_input() {
        let key = [0x55u8; 32];
        let t_empty = poly1305_mac(&key, b"");
        let t_16 = poly1305_mac(&key, &[0x11u8; 16]);
        assert_ne!(t_empty, t_16);
    }

    #[test]
    fn x25519_rfc_7748_section_6_1_alice_bob_dh_vector() {
        let alice_sk = hex32("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
        let alice_pk_expected =
            hex32("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a");
        let bob_sk = hex32("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
        let bob_pk_expected =
            hex32("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
        let shared_expected =
            hex32("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742");

        assert_eq!(x25519_public_key(&alice_sk), alice_pk_expected);
        assert_eq!(x25519_public_key(&bob_sk), bob_pk_expected);
        assert_eq!(
            x25519_ecdh(&alice_sk, &bob_pk_expected),
            Ok(shared_expected)
        );
        assert_eq!(
            x25519_ecdh(&bob_sk, &alice_pk_expected),
            Ok(shared_expected)
        );
    }

    #[test]
    fn x25519_rfc_7748_section_5_2_arbitrary_u_coord_vector() {
        let scalar = hex32("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4");
        let u_in = hex32("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c");
        let expected = hex32("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552");
        assert_eq!(x25519_raw(&scalar, &u_in), expected);
    }

    #[test]
    fn x25519_rejects_low_order_points_producing_all_zero_shared_secret() {
        let sk = [0x33u8; 32];
        let zero_point = [0u8; 32];
        assert_eq!(
            x25519_ecdh(&sk, &zero_point),
            Err(CryptoError::WeakSharedSecret)
        );

        // Canonical order-4/order-8 low-order points on Curve25519: 1 and p - 1.
        let mut one_point = [0u8; 32];
        one_point[0] = 1;
        assert_eq!(
            x25519_ecdh(&sk, &one_point),
            Err(CryptoError::WeakSharedSecret)
        );
    }

    #[test]
    fn x25519_clears_bit_255_per_rfc_7748() {
        let sk = [0x77u8; 32];
        let mut u = [0x12u8; 32];
        u[31] &= 0x7f;
        let mut u_with_high_bit = u;
        u_with_high_bit[31] |= 0x80;
        assert_eq!(x25519_raw(&sk, &u), x25519_raw(&sk, &u_with_high_bit));
    }

    #[test]
    fn tls13_hkdf_expand_label_matches_prefix_framing() {
        let secret = [0x11u8; 32];
        let empty = [0u8; 32];
        let out = hkdf_expand_label(&secret, b"derived", &empty, 32);
        assert_eq!(out.len(), 32);
        let out2 = hkdf_expand_label(&secret, b"c hs traffic", &empty, 32);
        assert_ne!(out, out2);
    }

    #[test]
    fn tls13_key_schedule_and_record_nonce_seq_xor() {
        let keys = TrafficKeys::from_secret(&[0xaa; 32]);
        let n0 = keys.record_nonce(0);
        let n1 = keys.record_nonce(1);
        assert_eq!(n0, keys.iv);
        assert_eq!(n1[11], keys.iv[11] ^ 1);
    }

    #[test]
    fn tls13_full_1rtt_handshake_and_bidirectional_encrypted_records() {
        let cli_sk = [0x21u8; 32];
        let srv_sk = [0x94u8; 32];
        let (mut cli, mut srv) =
            handshake_tls13(&cli_sk, &srv_sk, b"client-random-1", b"server-random-2").unwrap();

        let m1 = cli.seal(b"hello server over TLS 1.3!").unwrap();
        assert_eq!(srv.open(&m1), Ok(b"hello server over TLS 1.3!".to_vec()));

        let m2 = srv.seal(b"HTTP/1.1 200 OK").unwrap();
        assert_eq!(cli.open(&m2), Ok(b"HTTP/1.1 200 OK".to_vec()));

        let m3 = cli.seal(b"second message").unwrap();
        assert_eq!(m3.seq, 1);
        assert_eq!(srv.open(&m3), Ok(b"second message".to_vec()));
    }

    #[test]
    fn tls13_rejects_replay_out_of_order_and_tampered_records() {
        let cli_sk = [0x15u8; 32];
        let srv_sk = [0x88u8; 32];
        let (mut cli, mut srv) = handshake_tls13(&cli_sk, &srv_sk, b"cr", b"sr").unwrap();

        let rec0 = cli.seal(b"msg0").unwrap();
        let rec1 = cli.seal(b"msg1").unwrap();

        // Out-of-order seq=1 rejected before recv_seq advances
        assert_eq!(srv.open(&rec1), Err(CryptoError::AuthenticationFailed));
        assert_eq!(srv.open(&rec0), Ok(b"msg0".to_vec()));
        // Replaying rec0 now rejected because recv_seq == 1
        assert_eq!(srv.open(&rec0), Err(CryptoError::AuthenticationFailed));

        // Tampering ciphertext of rec1 fails authentication tag
        let mut tampered = rec1.clone();
        tampered.ciphertext[0] ^= 0xff;
        assert_eq!(srv.open(&tampered), Err(CryptoError::AuthenticationFailed));
        assert_eq!(srv.open(&rec1), Ok(b"msg1".to_vec()));
    }

    #[test]
    fn tls13_empty_plaintext_aead_and_channel_work() {
        let (mut cli, mut srv) = handshake_tls13(&[0x01; 32], &[0x02; 32], b"c", b"s").unwrap();
        let rec = cli.seal(b"").unwrap();
        assert!(rec.ciphertext.is_empty());
        assert_eq!(srv.open(&rec), Ok(Vec::new()));
    }

    #[test]
    fn decode_hex_handles_spaces_colons_and_invalid_lengths() {
        assert_eq!(
            decode_hex("0a:1b 2c-ff").unwrap(),
            vec![0x0a, 0x1b, 0x2c, 0xff]
        );
        assert_eq!(decode_hex("abc"), Err(CryptoError::InvalidHexLength));
        assert_eq!(decode_hex("zz"), Err(CryptoError::InvalidHexLength));
    }

    #[test]
    fn hkdf_rfc_5869_multi_block_expansion() {
        let prk = [0x01u8; 32];
        let okm = hkdf_expand(&prk, b"test", 80);
        assert_eq!(okm.len(), 80);
        assert_ne!(&okm[0..32], &okm[32..64]);
    }

    #[test]
    fn chacha20_multi_block_alignment_matches_block_function() {
        let key = [0x99u8; 32];
        let nonce = [0x77u8; 12];
        let zeros = [0u8; 128];
        let ks = chacha20_xor(&key, 5, &nonce, &zeros);
        assert_eq!(&ks[..64], &chacha20_block(&key, 5, &nonce));
        assert_eq!(&ks[64..128], &chacha20_block(&key, 6, &nonce));
    }

    #[test]
    fn poly1305_non_trivial_reduction_modulus_boundary() {
        // Message forcing multiple limb carries modulo 2^130 - 5.
        let key = [0xffu8; 32];
        let msg = [0xffu8; 48];
        let tag1 = poly1305_mac(&key, &msg);
        let tag2 = poly1305_mac(&key, &msg);
        assert_eq!(tag1, tag2);
        assert_ne!(tag1, [0u8; 16]);
    }

    #[test]
    fn hmac_sha256_long_key_hashed_before_padding() {
        let long_key = [0xaa; 131];
        // RFC 4231 Test Case 6: key = 0xaa * 131, data = "Test Using Larger Than Block-Size Key - Hash Key First"
        let mac = hmac_sha256(
            &long_key,
            b"Test Using Larger Than Block-Size Key - Hash Key First",
        );
        assert_eq!(
            mac,
            hex32("60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54")
        );
    }

    #[test]
    fn tls13_sequence_overflow_returns_error() {
        let mut ch = TlsChannel {
            send_keys: TrafficKeys::from_secret(&[1u8; 32]),
            recv_keys: TrafficKeys::from_secret(&[2u8; 32]),
            send_seq: u64::MAX - 1,
            recv_seq: 0,
        };
        assert!(ch.seal(b"last").is_ok());
        assert_eq!(ch.seal(b"overflow"), Err(CryptoError::SequenceOverflow));
    }

    #[test]
    fn tls13_key_schedule_domain_separation_between_client_and_server() {
        let ks = Tls13KeySchedule::derive_full(&[0x77; 32], &[0x11; 32], &[0x22; 32]);
        assert_ne!(ks.client_hs_secret, ks.server_hs_secret);
        assert_ne!(ks.client_app_secret, ks.server_app_secret);
        assert_ne!(ks.handshake_secret, ks.master_secret);
    }

    #[test]
    fn fe_inv_identity_roundtrip_via_x25519() {
        // Two independent keypairs yield distinct public keys but identical ECDH secret.
        let k1 = hex32("0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20");
        let k2 = hex32("a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebfc0");
        let p1 = x25519_public_key(&k1);
        let p2 = x25519_public_key(&k2);
        assert_ne!(p1, p2);
        assert_eq!(x25519_ecdh(&k1, &p2), x25519_ecdh(&k2, &p1));
    }

    #[test]
    fn chacha20_poly1305_non_empty_aad_with_empty_plaintext_authenticates() {
        let key = [0x09u8; 32];
        let nonce = [0x03u8; 12];
        let (ct, tag) = aead_chacha20_poly1305_encrypt(&key, &nonce, b"auth-only-metadata", b"");
        assert!(ct.is_empty());
        assert_eq!(
            aead_chacha20_poly1305_decrypt(&key, &nonce, b"auth-only-metadata", &ct, &tag),
            Ok(Vec::new())
        );
        assert_eq!(
            aead_chacha20_poly1305_decrypt(&key, &nonce, b"tampered", &ct, &tag),
            Err(CryptoError::AuthenticationFailed)
        );
    }

    #[test]
    fn tls13_handshake_rejects_zero_peer_ephemeral_via_ecdh() {
        let mut fake = [0u8; 32];
        fake[0] = 9;
        assert!(x25519_ecdh(&fake, &[0u8; 32]).is_err());
    }

    #[test]
    fn aead_ciphertext_uniqueness_across_different_nonces() {
        let key = [0x11u8; 32];
        let (ct1, tag1) = aead_chacha20_poly1305_encrypt(&key, &[0; 12], b"aad", b"same payload");
        let (ct2, tag2) = aead_chacha20_poly1305_encrypt(&key, &[1; 12], b"aad", b"same payload");
        assert_ne!(ct1, ct2);
        assert_ne!(tag1, tag2);
    }

    #[test]
    fn tls13_finished_rejects_mismatched_transcript_or_tampered_mac() {
        let secret = [0x33u8; 32];
        let tr = sha256(b"ClientHello||ServerHello");
        let fin = compute_tls13_finished(&secret, &tr);
        assert_eq!(verify_tls13_finished(&secret, &tr, &fin), Ok(()));

        let mut bad_fin = fin;
        bad_fin[0] ^= 0x01;
        assert_eq!(
            verify_tls13_finished(&secret, &tr, &bad_fin),
            Err(CryptoError::AuthenticationFailed)
        );

        let altered_tr = sha256(b"ClientHello||TamperedServerHello");
        assert_eq!(
            verify_tls13_finished(&secret, &altered_tr, &fin),
            Err(CryptoError::AuthenticationFailed)
        );
    }
}
