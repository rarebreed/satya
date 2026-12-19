//! Cryptographic digest, HMAC, Base64, constant-time comparison, FNV-1a hash,
//! and semaphore-bounded Argon2id password hashing helpers.

use std::sync::{Arc, OnceLock};

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD as BASE64_URL_SAFE_NO_PAD};
use rand::TryRng as _;
use tokio::sync::Semaphore;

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

static ARGON2_SEMAPHORE: OnceLock<Arc<Semaphore>> = OnceLock::new();
static DUMMY_ARGON2_HASH: OnceLock<String> = OnceLock::new();

fn argon2_semaphore() -> &'static Arc<Semaphore> {
    ARGON2_SEMAPHORE.get_or_init(|| {
        let permits = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 4))
            .unwrap_or(2);
        Arc::new(Semaphore::new(permits))
    })
}

/// Returns a lazily generated Argon2id hash used as a constant-cost timing equalizer
/// when login verification fails to find the username.
pub fn dummy_argon2_hash() -> &'static str {
    DUMMY_ARGON2_HASH
        .get_or_init(|| hash_secret("satya-dummy-timing-equalizer-secret").unwrap_or_default())
}

/// Computes a standard FIPS 180-4 SHA-256 32-byte digest.
#[must_use]
pub fn sha256_digest(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().enumerate().take(16) {
            let j = i * 4;
            *word = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Computes lowercase hex-encoded SHA-256 over `data`.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(sha256_digest(data))
}

/// Computes lowercase hex-encoded RFC 2104 HMAC-SHA256.
#[must_use]
pub fn hmac_sha256_hex(key: &[u8], message: &[u8]) -> String {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256_digest(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut o_key_pad = Vec::with_capacity(64 + 32);
    let mut i_key_pad = Vec::with_capacity(64 + message.len());
    for &b in &key_block {
        o_key_pad.push(b ^ 0x5c);
        i_key_pad.push(b ^ 0x36);
    }
    i_key_pad.extend_from_slice(message);
    let inner_hash = sha256_digest(&i_key_pad);
    o_key_pad.extend_from_slice(&inner_hash);
    sha256_hex(&o_key_pad)
}

/// Standard padded Base64 encoder backed by `base64`.
#[must_use]
pub fn base64_encode(data: &[u8]) -> String {
    BASE64_STANDARD.encode(data)
}

/// Standard Base64 decoder accepting surrounding ASCII whitespace.
pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: String = input.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    BASE64_STANDARD
        .decode(clean.as_bytes())
        .map_err(|err| format!("Invalid Base64 payload: {err}"))
}

/// Fills `buf` with cryptographically secure random bytes from the OS CSPRNG.
///
/// # Panics
/// Panics if the underlying OS CSPRNG fails.
pub fn fill_csprng_bytes(buf: &mut [u8]) {
    if let Err(err) = rand::rngs::SysRng.try_fill_bytes(buf) {
        panic!("OS CSPRNG failure: {err}");
    }
}

/// Generates a 256-bit CSPRNG token encoded with URL-safe unpadded Base64 and prefixed with `prefix`.
#[must_use]
pub fn generate_secure_token(prefix: &str) -> String {
    let mut bytes = [0u8; 32];
    fill_csprng_bytes(&mut bytes);
    let encoded = BASE64_URL_SAFE_NO_PAD.encode(bytes);
    format!("{prefix}{encoded}")
}

/// Computes the canonical SHA-256 hex digest used to store and look up bearer auth tokens.
#[must_use]
pub fn hash_auth_token(raw_token: &str) -> String {
    let clean = raw_token.strip_prefix("Bearer ").unwrap_or(raw_token).trim();
    sha256_hex(clean.as_bytes())
}

/// Constant-time string equality comparison for bearer tokens, secrets, and HMAC signatures.
#[must_use]
pub fn ct_eq_str(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Computes a deterministic 64-bit FNV-1a hash used for anonymized rate-limit key logging.
#[must_use]
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325_u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Hashes a password or secret synchronously with Argon2id.
pub fn hash_secret(secret: &str) -> anyhow::Result<String> {
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(secret.as_bytes())
        .map_err(|e| anyhow::anyhow!("Argon2 password hashing failed: {e}"))?;
    Ok(hash.to_string())
}

/// Hashes a password or secret on a bounded blocking worker pool (`ARGON2_SEMAPHORE`).
pub async fn hash_secret_async(secret: String) -> anyhow::Result<String> {
    let _permit = argon2_semaphore()
        .acquire()
        .await
        .map_err(|_| anyhow::anyhow!("Argon2 worker pool closed"))?;
    tokio::task::spawn_blocking(move || hash_secret(&secret))
        .await
        .map_err(|e| anyhow::anyhow!("Argon2 worker task failed: {e}"))?
}

/// Verifies a plaintext secret against a stored Argon2id PHC hash synchronously.
#[must_use]
pub fn verify_secret(secret: &str, encoded_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(encoded_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(secret.as_bytes(), &parsed)
        .is_ok()
}

/// Verifies a plaintext secret on a bounded blocking worker pool (`ARGON2_SEMAPHORE`).
pub async fn verify_secret_async(secret: String, encoded_hash: String) -> bool {
    let Ok(_permit) = argon2_semaphore().acquire().await else {
        return false;
    };
    tokio::task::spawn_blocking(move || verify_secret(&secret, &encoded_hash))
        .await
        .unwrap_or(false)
}
