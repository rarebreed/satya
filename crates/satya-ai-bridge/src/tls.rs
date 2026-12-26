//! Post-quantum hybrid TLS `CryptoProvider` setup (`X25519MLKEM768` + 256-bit TLS 1.3 AEAD).

use rustls::crypto::{CryptoProvider, aws_lc_rs};

/// Returns a [`CryptoProvider`] backed by `aws-lc-rs` that prioritizes post-quantum hybrid
/// `X25519MLKEM768` key exchange and 256-bit TLS 1.3 AEAD cipher suites.
#[must_use]
pub fn pqc_crypto_provider() -> CryptoProvider {
    let mut provider = aws_lc_rs::default_provider();
    provider.kx_groups.sort_by_key(|g| {
        if g.name() == rustls::NamedGroup::X25519MLKEM768 {
            0
        } else {
            1
        }
    });
    provider.cipher_suites.sort_by_key(|cs| match cs.suite() {
        rustls::CipherSuite::TLS13_AES_256_GCM_SHA384 => 0,
        rustls::CipherSuite::TLS13_CHACHA20_POLY1305_SHA256 => 1,
        rustls::CipherSuite::TLS13_AES_128_GCM_SHA256 => 2,
        _ => 3,
    });
    provider
}

/// Installs the post-quantum `aws-lc-rs` [`CryptoProvider`] as the process-wide `rustls` default.
pub fn install_pqc_crypto_provider() {
    let _ = pqc_crypto_provider().install_default();
}
