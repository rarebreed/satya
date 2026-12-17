//! Cryptographic digest, HMAC, Base64, constant-time comparison, FNV-1a hash,
//! AES-256-GCM envelope encryption, and semaphore-bounded Argon2id password hashing helpers.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use argon2::{
    Argon2,
    password_hash::{
        PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
        rand_core::{OsRng, RngCore},
    },
};
use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::hkdf::{HKDF_SHA256, KeyType, Salt};
use aws_lc_rs::hmac::{HMAC_SHA256, Key as HmacKey, sign as hmac_sign};
use base64::Engine as _;
use base64::engine::general_purpose::{
    STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD as BASE64_URL_SAFE_NO_PAD,
};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
use zeroize::{Zeroize, Zeroizing};

const VAULT_ENC_PREFIX: &str = "enc:v1:";
const MIN_MASTER_KEY_BYTES: usize = 32;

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

/// Computes a standard FIPS 180-4 SHA-256 32-byte digest using `aws-lc-rs`.
#[must_use]
pub fn sha256_digest(data: &[u8]) -> [u8; 32] {
    let d = digest(&SHA256, data);
    let mut out = [0u8; 32];
    out.copy_from_slice(d.as_ref());
    out
}

/// Computes lowercase hex-encoded SHA-256 over `data`.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(sha256_digest(data))
}

/// Computes lowercase hex-encoded RFC 2104 HMAC-SHA256 using `aws-lc-rs`.
#[must_use]
pub fn hmac_sha256_hex(key: &[u8], message: &[u8]) -> String {
    let mac_key = HmacKey::new(HMAC_SHA256, key);
    let tag = hmac_sign(&mac_key, message);
    hex::encode(tag.as_ref())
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

/// Generates a 256-bit CSPRNG token encoded with URL-safe unpadded Base64 and prefixed with `prefix`.
#[must_use]
pub fn generate_secure_token(prefix: &str) -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let encoded = BASE64_URL_SAFE_NO_PAD.encode(bytes);
    bytes.zeroize();
    format!("{prefix}{encoded}")
}

/// Computes the canonical SHA-256 hex digest used to store and look up bearer auth tokens.
#[must_use]
pub fn hash_auth_token(raw_token: &str) -> String {
    let clean = raw_token.strip_prefix("Bearer ").unwrap_or(raw_token).trim();
    sha256_hex(clean.as_bytes())
}

/// Constant-time string equality comparison for bearer tokens, secrets, and HMAC signatures.
///
/// Compares fixed-length SHA-256 digests via `subtle::ConstantTimeEq` so neither timing nor
/// secret length is leaked, and additionally verifies byte-level equality when lengths match.
#[must_use]
pub fn ct_eq_str(a: &str, b: &str) -> bool {
    let da = sha256_digest(a.as_bytes());
    let db = sha256_digest(b.as_bytes());
    let digest_eq = da.ct_eq(&db);
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let len_eq = ab.len().ct_eq(&bb.len());
    let byte_eq = if ab.len() == bb.len() {
        ab.ct_eq(bb)
    } else {
        subtle::Choice::from(0u8)
    };
    bool::from(digest_eq & len_eq & byte_eq)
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

struct Aes256GcmKeyType;
impl KeyType for Aes256GcmKeyType {
    fn len(&self) -> usize {
        32
    }
}

fn derive_vault_dek(master_key: &[u8], kid: &str) -> anyhow::Result<LessSafeKey> {
    if master_key.len() < MIN_MASTER_KEY_BYTES {
        anyhow::bail!(
            "Vault master key must be at least {MIN_MASTER_KEY_BYTES} bytes (got {})",
            master_key.len()
        );
    }
    let salt = Salt::new(HKDF_SHA256, b"satya-vault-v1");
    let prk = salt.extract(master_key);
    let info_label = format!("aes-256-gcm:{kid}");
    let info_slices = [info_label.as_bytes()];
    let okm = prk
        .expand(&info_slices, Aes256GcmKeyType)
        .map_err(|_| anyhow::anyhow!("HKDF expand failed for vault key '{kid}'"))?;
    let mut raw_dek = Zeroizing::new([0u8; 32]);
    okm.fill(raw_dek.as_mut())
        .map_err(|_| anyhow::anyhow!("HKDF fill failed for vault key '{kid}'"))?;
    let unbound = UnboundKey::new(&AES_256_GCM, raw_dek.as_ref())
        .map_err(|_| anyhow::anyhow!("Failed to initialize AES-256-GCM key"))?;
    Ok(LessSafeKey::new(unbound))
}

fn parse_master_key_bytes(raw: &str) -> anyhow::Result<Zeroizing<Vec<u8>>> {
    let trimmed = raw.trim();
    if let Some(b64) = trimmed.strip_prefix("base64:") {
        let decoded = BASE64_STANDARD
            .decode(b64.trim())
            .map_err(|e| anyhow::anyhow!("Invalid base64 vault master key: {e}"))?;
        if decoded.len() < MIN_MASTER_KEY_BYTES {
            anyhow::bail!("Decoded base64 vault master key must be >= {MIN_MASTER_KEY_BYTES} bytes");
        }
        return Ok(Zeroizing::new(decoded));
    }
    if let Some(hx) = trimmed.strip_prefix("hex:") {
        let decoded =
            hex::decode(hx.trim()).map_err(|e| anyhow::anyhow!("Invalid hex vault key: {e}"))?;
        if decoded.len() < MIN_MASTER_KEY_BYTES {
            anyhow::bail!("Decoded hex vault master key must be >= {MIN_MASTER_KEY_BYTES} bytes");
        }
        return Ok(Zeroizing::new(decoded));
    }
    let bytes = trimmed.as_bytes().to_vec();
    if bytes.len() < MIN_MASTER_KEY_BYTES {
        anyhow::bail!(
            "SATYA_VAULT_MASTER_KEY must be at least {MIN_MASTER_KEY_BYTES} bytes (got {})",
            bytes.len()
        );
    }
    Ok(Zeroizing::new(bytes))
}

fn sanitize_kid(raw: &str) -> anyhow::Result<String> {
    let clean = raw.trim();
    if clean.is_empty()
        || clean.len() > 24
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        anyhow::bail!("Invalid vault key id '{clean}'");
    }
    Ok(clean.to_string())
}

/// Application-layer AES-256-GCM envelope cipher for sensitive SQLite vault and outbox columns.
///
/// Format: `enc:v1:<kid>:<12B_nonce_b64url>:<ciphertext_and_tag_b64url>` with AAD binding
/// `"{table}:{row_id}"`. When `SATYA_VAULT_MASTER_KEY` is unset, operates in transparent
/// pass-through mode so local dev/test workflows without a key continue functioning.
pub struct VaultCipher {
    active_kid: Option<String>,
    keys: HashMap<String, LessSafeKey>,
}

impl VaultCipher {
    /// Constructs a disabled pass-through cipher (no encryption key configured).
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            active_kid: None,
            keys: HashMap::new(),
        }
    }

    /// Constructs a [`VaultCipher`] from explicit active and rotated previous key materials.
    pub fn from_keys(
        active_kid: &str,
        active_master_key: &[u8],
        previous_keys: &[(&str, &[u8])],
    ) -> anyhow::Result<Self> {
        let kid = sanitize_kid(active_kid)?;
        let mut keys = HashMap::new();
        keys.insert(kid.clone(), derive_vault_dek(active_master_key, &kid)?);
        for (prev_kid_raw, prev_bytes) in previous_keys {
            let pkid = sanitize_kid(prev_kid_raw)?;
            keys.insert(pkid.clone(), derive_vault_dek(prev_bytes, &pkid)?);
        }
        Ok(Self {
            active_kid: Some(kid),
            keys,
        })
    }

    /// Loads active and previous vault keys from `SATYA_VAULT_MASTER_KEY`,
    /// `SATYA_VAULT_KEY_ID` (default `"k1"`), and `SATYA_VAULT_PREVIOUS_KEYS`.
    pub fn from_env() -> anyhow::Result<Self> {
        let Ok(raw_master) = std::env::var("SATYA_VAULT_MASTER_KEY") else {
            return Ok(Self::disabled());
        };
        if raw_master.trim().is_empty() {
            return Ok(Self::disabled());
        }
        let active_bytes = parse_master_key_bytes(&raw_master)?;
        let active_kid_raw = std::env::var("SATYA_VAULT_KEY_ID").unwrap_or_else(|_| "k1".into());
        let active_kid = sanitize_kid(&active_kid_raw)?;
        let mut keys = HashMap::new();
        keys.insert(
            active_kid.clone(),
            derive_vault_dek(active_bytes.as_ref(), &active_kid)?,
        );

        if let Ok(prev_raw) = std::env::var("SATYA_VAULT_PREVIOUS_KEYS") {
            for entry in prev_raw.split(',') {
                let entry = entry.trim();
                if entry.is_empty() {
                    continue;
                }
                let Some((k, secret)) = entry.split_once(':') else {
                    anyhow::bail!("SATYA_VAULT_PREVIOUS_KEYS entries must have format 'kid:secret'");
                };
                let pkid = sanitize_kid(k)?;
                let pbytes = parse_master_key_bytes(secret)?;
                keys.insert(pkid.clone(), derive_vault_dek(pbytes.as_ref(), &pkid)?);
            }
        }

        Ok(Self {
            active_kid: Some(active_kid),
            keys,
        })
    }

    /// Returns `true` when an active AES-256-GCM encryption key is configured.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.active_kid.is_some()
    }

    /// Encrypts `plaintext` with AAD `"{table}:{row_id}"`, or returns `plaintext` untouched when disabled.
    pub fn encrypt_field(
        &self,
        table: &str,
        row_id: &str,
        plaintext: &str,
    ) -> anyhow::Result<String> {
        let Some(ref kid) = self.active_kid else {
            return Ok(plaintext.to_string());
        };
        let key = self
            .keys
            .get(kid)
            .ok_or_else(|| anyhow::anyhow!("Active vault key '{kid}' missing"))?;
        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        let aad_str = format!("{table}:{row_id}");
        let mut in_out = plaintext.as_bytes().to_vec();
        key.seal_in_place_append_tag(nonce, Aad::from(aad_str.as_bytes()), &mut in_out)
            .map_err(|_| anyhow::anyhow!("AES-256-GCM seal failed"))?;
        let nonce_b64 = BASE64_URL_SAFE_NO_PAD.encode(nonce_bytes);
        let ct_b64 = BASE64_URL_SAFE_NO_PAD.encode(&in_out);
        Ok(format!("{VAULT_ENC_PREFIX}{kid}:{nonce_b64}:{ct_b64}"))
    }

    /// Decrypts a stored `enc:v1:...` field using AAD `"{table}:{row_id}"`, transparently
    /// returning legacy plaintext values that do not carry the `enc:v1:` prefix.
    pub fn decrypt_field(
        &self,
        table: &str,
        row_id: &str,
        stored: &str,
    ) -> anyhow::Result<String> {
        let Some(rest) = stored.strip_prefix(VAULT_ENC_PREFIX) else {
            return Ok(stored.to_string());
        };
        let mut parts = rest.splitn(3, ':');
        let kid = parts
            .next()
            .ok_or_else(|| anyhow::anyhow!("Malformed encrypted vault field: missing kid"))?;
        let nonce_b64 = parts
            .next()
            .ok_or_else(|| anyhow::anyhow!("Malformed encrypted vault field: missing nonce"))?;
        let ct_b64 = parts
            .next()
            .ok_or_else(|| anyhow::anyhow!("Malformed encrypted vault field: missing ciphertext"))?;
        let key = self
            .keys
            .get(kid)
            .ok_or_else(|| anyhow::anyhow!("Unknown vault key id '{kid}'"))?;
        let nonce_vec = BASE64_URL_SAFE_NO_PAD
            .decode(nonce_b64)
            .map_err(|e| anyhow::anyhow!("Invalid vault nonce base64: {e}"))?;
        let nonce_arr: [u8; 12] = nonce_vec
            .try_into()
            .map_err(|_| anyhow::anyhow!("Invalid vault nonce length"))?;
        let mut buf = BASE64_URL_SAFE_NO_PAD
            .decode(ct_b64)
            .map_err(|e| anyhow::anyhow!("Invalid vault ciphertext base64: {e}"))?;
        let aad_str = format!("{table}:{row_id}");
        let plain = key
            .open_in_place(
                Nonce::assume_unique_for_key(nonce_arr),
                Aad::from(aad_str.as_bytes()),
                &mut buf,
            )
            .map_err(|_| anyhow::anyhow!("Vault field authentication/decryption failed"))?;
        String::from_utf8(plain.to_vec())
            .map_err(|e| anyhow::anyhow!("Decrypted vault field is not valid UTF-8: {e}"))
    }
}

/// Encrypts a SQLite vault column using [`VaultCipher::from_env`].
pub fn encrypt_vault_column(table: &str, row_id: &str, plaintext: &str) -> anyhow::Result<String> {
    VaultCipher::from_env()?.encrypt_field(table, row_id, plaintext)
}

/// Decrypts a SQLite vault column using [`VaultCipher::from_env`].
pub fn decrypt_vault_column(table: &str, row_id: &str, stored: &str) -> anyhow::Result<String> {
    VaultCipher::from_env()?.decrypt_field(table, row_id, stored)
}

/// Hashes a password or secret synchronously with Argon2id.
pub fn hash_secret(secret: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(secret.as_bytes(), &salt)
        .map_err(|e| anyhow::anyhow!("Argon2 password hashing failed: {e}"))?;
    Ok(hash.to_string())
}

/// Hashes a password or secret on a bounded blocking worker pool (`ARGON2_SEMAPHORE`).
pub async fn hash_secret_async(secret: String) -> anyhow::Result<String> {
    let secret = Zeroizing::new(secret);
    let _permit = argon2_semaphore()
        .acquire()
        .await
        .map_err(|_| anyhow::anyhow!("Argon2 worker pool closed"))?;
    tokio::task::spawn_blocking(move || hash_secret(secret.as_str()))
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
    let secret = Zeroizing::new(secret);
    let Ok(_permit) = argon2_semaphore().acquire().await else {
        return false;
    };
    tokio::task::spawn_blocking(move || verify_secret(secret.as_str(), &encoded_hash))
        .await
        .unwrap_or(false)
}
