//! 客户端密码学原语（零 `unsafe`；SHA-256 用 `sha2`，其余为纯 Rust 实现）：
//! - RFC 2104 HMAC-SHA256
//! - RFC 6070 PBKDF2-HMAC-SHA256
//! - RFC 8439 ChaCha20-Poly1305 AEAD

use std::fmt::Write as _;

use sha2::{Digest as _, Sha256};

const ENVELOPE_MAGIC: &[u8; 8] = b"PLINTH1\0";
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;

/// 默认 PBKDF2-HMAC-SHA256 迭代次数（平衡桌面与无原生加速端派生耗时）。
pub const DEFAULT_KDF_ITERATIONS: u32 = 100_000;

/// 将字节切片格式化为小写十六进制字符串。
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// 计算 FIPS 180-4 SHA-256 摘要（32 字节）。
pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// 计算小写十六进制 SHA-256 摘要。
pub fn sha256_hex(data: &[u8]) -> String {
    hex_encode(&sha256(data))
}

/// 计算 RFC 2104 HMAC-SHA256。
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let inner = Sha256::new_with_prefix(k_block.map(|b| b ^ 0x36)).chain_update(data);
    Sha256::new_with_prefix(k_block.map(|b| b ^ 0x5c))
        .chain_update(inner.finalize())
        .finalize()
        .into()
}

/// 计算 RFC 6070 PBKDF2-HMAC-SHA256，支持任意输出长度 `dk_len`。
pub fn pbkdf2_hmac_sha256_vec(
    password: &[u8],
    salt: &[u8],
    iterations: u32,
    dk_len: usize,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(dk_len);
    let mut block_index: u32 = 1;
    let iters = iterations.max(1);
    while out.len() < dk_len {
        let mut msg = Vec::with_capacity(salt.len() + 4);
        msg.extend_from_slice(salt);
        msg.extend_from_slice(&block_index.to_be_bytes());
        let mut u = hmac_sha256(password, &msg);
        let mut acc = u;
        for _ in 1..iters {
            u = hmac_sha256(password, &u);
            for (dst, src) in acc.iter_mut().zip(u.iter()) {
                *dst ^= *src;
            }
        }
        let take = (dk_len - out.len()).min(32);
        out.extend_from_slice(&acc[..take]);
        block_index = block_index.wrapping_add(1);
    }
    out
}

/// 从用户 E2EE 主口令与命名空间盐派生 256 位对称主密钥。
pub fn derive_master_key(passphrase: &str, salt: &[u8]) -> [u8; 32] {
    let derived = pbkdf2_hmac_sha256_vec(passphrase.as_bytes(), salt, DEFAULT_KDF_ITERATIONS, 32);
    let mut key = [0u8; 32];
    key.copy_from_slice(&derived);
    key
}

fn quarter_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(16);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(12);

    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(8);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(7);
}

fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let le32 = |slice: &[u8]| u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
    let init: [u32; 16] = [
        0x61707865,
        0x3320646e,
        0x79622d32,
        0x6b206574,
        le32(&key[0..4]),
        le32(&key[4..8]),
        le32(&key[8..12]),
        le32(&key[12..16]),
        le32(&key[16..20]),
        le32(&key[20..24]),
        le32(&key[24..28]),
        le32(&key[28..32]),
        counter,
        le32(&nonce[0..4]),
        le32(&nonce[4..8]),
        le32(&nonce[8..12]),
    ];
    let mut state = init;
    for _ in 0..10 {
        quarter_round(&mut state, 0, 4, 8, 12);
        quarter_round(&mut state, 1, 5, 9, 13);
        quarter_round(&mut state, 2, 6, 10, 14);
        quarter_round(&mut state, 3, 7, 11, 15);
        quarter_round(&mut state, 0, 5, 10, 15);
        quarter_round(&mut state, 1, 6, 11, 12);
        quarter_round(&mut state, 2, 7, 8, 13);
        quarter_round(&mut state, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        let word = state[i].wrapping_add(init[i]);
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}

fn chacha20_xor(key: &[u8; 32], mut counter: u32, nonce: &[u8; 12], data: &mut [u8]) {
    for chunk in data.chunks_mut(64) {
        let block = chacha20_block(key, counter, nonce);
        for (b, k) in chunk.iter_mut().zip(block.iter()) {
            *b ^= *k;
        }
        counter = counter.wrapping_add(1);
    }
}

/// RFC 8439 Poly1305 一次性 MAC（26-bit limb 安全实现，模 `2^130 - 5`）。
fn poly1305_mac(key: &[u8; 32], msg: &[u8]) -> [u8; 16] {
    let le32 = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    let t0 = le32(&key[0..4]) & 0x0fff_ffff;
    let t1 = le32(&key[4..8]) & 0x0fff_fffc;
    let t2 = le32(&key[8..12]) & 0x0fff_fffc;
    let t3 = le32(&key[12..16]) & 0x0fff_fffc;

    let r0 = u64::from(t0 & 0x03ff_ffff);
    let r1 = u64::from(((t0 >> 26) | (t1 << 6)) & 0x03ff_ffff);
    let r2 = u64::from(((t1 >> 20) | (t2 << 12)) & 0x03ff_ffff);
    let r3 = u64::from(((t2 >> 14) | (t3 << 18)) & 0x03ff_ffff);
    let r4 = u64::from((t3 >> 8) & 0x03ff_ffff);

    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;

    let (mut h0, mut h1, mut h2, mut h3, mut h4) = (0u64, 0u64, 0u64, 0u64, 0u64);

    for chunk in msg.chunks(16) {
        let mut block = [0u8; 17];
        block[..chunk.len()].copy_from_slice(chunk);
        block[chunk.len()] = 1;

        let b0 = u64::from(le32(&block[0..4]));
        let b1 = u64::from(le32(&block[4..8]));
        let b2 = u64::from(le32(&block[8..12]));
        let b3 = u64::from(le32(&block[12..16]));
        let hibit = u64::from(block[16]);

        h0 += b0 & 0x03ff_ffff;
        h1 += ((b0 >> 26) | (b1 << 6)) & 0x03ff_ffff;
        h2 += ((b1 >> 20) | (b2 << 12)) & 0x03ff_ffff;
        h3 += ((b2 >> 14) | (b3 << 18)) & 0x03ff_ffff;
        h4 += (b3 >> 8) | (hibit << 24);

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

    let mut g0 = h0.wrapping_add(5);
    c = g0 >> 26;
    g0 &= 0x03ff_ffff;
    let mut g1 = h1.wrapping_add(c);
    c = g1 >> 26;
    g1 &= 0x03ff_ffff;
    let mut g2 = h2.wrapping_add(c);
    c = g2 >> 26;
    g2 &= 0x03ff_ffff;
    let mut g3 = h3.wrapping_add(c);
    c = g3 >> 26;
    g3 &= 0x03ff_ffff;
    let g4 = h4.wrapping_add(c).wrapping_sub(1 << 26);

    let mask = (g4 >> 63).wrapping_sub(1);
    g0 &= mask;
    g1 &= mask;
    g2 &= mask;
    g3 &= mask;
    let g4 = g4 & mask;
    let nmask = !mask;
    h0 = (h0 & nmask) | g0;
    h1 = (h1 & nmask) | g1;
    h2 = (h2 & nmask) | g2;
    h3 = (h3 & nmask) | g3;
    h4 = (h4 & nmask) | g4;

    let w0 = (h0 | (h1 << 26)) as u32;
    let w1 = ((h1 >> 6) | (h2 << 20)) as u32;
    let w2 = ((h2 >> 12) | (h3 << 14)) as u32;
    let w3 = ((h3 >> 18) | (h4 << 8)) as u32;

    let mut acc = u64::from(w0) + u64::from(le32(&key[16..20]));
    let f0 = acc as u32;
    acc = u64::from(w1) + u64::from(le32(&key[20..24])) + (acc >> 32);
    let f1 = acc as u32;
    acc = u64::from(w2) + u64::from(le32(&key[24..28])) + (acc >> 32);
    let f2 = acc as u32;
    acc = u64::from(w3) + u64::from(le32(&key[28..32])) + (acc >> 32);
    let f3 = acc as u32;

    let mut tag = [0u8; 16];
    tag[0..4].copy_from_slice(&f0.to_le_bytes());
    tag[4..8].copy_from_slice(&f1.to_le_bytes());
    tag[8..12].copy_from_slice(&f2.to_le_bytes());
    tag[12..16].copy_from_slice(&f3.to_le_bytes());
    tag
}

fn poly1305_aead_input(aad: &[u8], ciphertext: &[u8]) -> Vec<u8> {
    let pad16 = |len: usize| (16 - (len % 16)) % 16;
    let mut mac_data = Vec::with_capacity(
        aad.len() + pad16(aad.len()) + ciphertext.len() + pad16(ciphertext.len()) + 16,
    );
    mac_data.extend_from_slice(aad);
    mac_data.resize(mac_data.len() + pad16(aad.len()), 0);
    mac_data.extend_from_slice(ciphertext);
    mac_data.resize(mac_data.len() + pad16(ciphertext.len()), 0);
    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ciphertext.len() as u64).to_le_bytes());
    mac_data
}

/// RFC 8439 ChaCha20-Poly1305 AEAD 加密，返回 `(密文, 16 字节认证标签)`。
pub fn chacha20_poly1305_seal(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    plaintext: &[u8],
) -> (Vec<u8>, [u8; 16]) {
    let poly_block = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&poly_block[..32]);

    let mut ciphertext = plaintext.to_vec();
    chacha20_xor(key, 1, nonce, &mut ciphertext);
    let mac_input = poly1305_aead_input(aad, &ciphertext);
    let tag = poly1305_mac(&poly_key, &mac_input);
    (ciphertext, tag)
}

/// RFC 8439 ChaCha20-Poly1305 AEAD 解密与常量时间认证校验。
///
/// # Errors
/// 认证标签不匹配时返回错误，绝不返回未校验明文。
pub fn chacha20_poly1305_open(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    ciphertext: &[u8],
    tag: &[u8; 16],
) -> Result<Vec<u8>, String> {
    let poly_block = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&poly_block[..32]);

    let mac_input = poly1305_aead_input(aad, ciphertext);
    let expected = poly1305_mac(&poly_key, &mac_input);
    let mut diff = 0u8;
    for (a, b) in expected.iter().zip(tag.iter()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err("E2EE authentication tag verification failed.".to_owned());
    }

    let mut plaintext = ciphertext.to_vec();
    chacha20_xor(key, 1, nonce, &mut plaintext);
    Ok(plaintext)
}

/// 使用 256 位密钥加密数据封装为自包含信封（`PLINTH1\0` || 12B nonce || ciphertext || 16B tag）。
///
/// # Errors
/// 系统密码学随机数生成器不可用时返回错误。
pub fn encrypt_blob(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let nonce = fresh_nonce()?;
    let (ciphertext, tag) = chacha20_poly1305_seal(key, &nonce, ENVELOPE_MAGIC, plaintext);
    let mut out = Vec::with_capacity(ENVELOPE_MAGIC.len() + NONCE_LEN + ciphertext.len() + TAG_LEN);
    out.extend_from_slice(ENVELOPE_MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    out.extend_from_slice(&tag);
    Ok(out)
}

/// 解密并认证 [`encrypt_blob`] 产生的密文信封。
///
/// # Errors
/// 信封头不正确、长度不足或认证标签被篡改时返回错误。
pub fn decrypt_blob(key: &[u8; 32], envelope: &[u8]) -> Result<Vec<u8>, String> {
    let min_len = ENVELOPE_MAGIC.len() + NONCE_LEN + TAG_LEN;
    if envelope.len() < min_len || &envelope[..ENVELOPE_MAGIC.len()] != ENVELOPE_MAGIC {
        return Err("Invalid encrypted blob header.".to_owned());
    }
    let nonce_start = ENVELOPE_MAGIC.len();
    let ct_start = nonce_start + NONCE_LEN;
    let tag_start = envelope.len() - TAG_LEN;
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(&envelope[nonce_start..ct_start]);
    let mut tag = [0u8; TAG_LEN];
    tag.copy_from_slice(&envelope[tag_start..]);
    chacha20_poly1305_open(
        key,
        &nonce,
        ENVELOPE_MAGIC,
        &envelope[ct_start..tag_start],
        &tag,
    )
}

fn fresh_nonce() -> Result<[u8; NONCE_LEN], String> {
    let mut buf = [0u8; NONCE_LEN];
    getrandom::getrandom(&mut buf)
        .map_err(|e| format!("OS CSPRNG unavailable for E2EE nonce: {e}"))?;
    Ok(buf)
}
