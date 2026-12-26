//! Axum-free & SQL-free AI service HTTP client and per-session BYOK guardrails (`satya-ai-bridge`).

pub mod client;
pub mod guardrails;
pub mod tls;

pub use client::*;
pub use guardrails::*;
pub use tls::{install_pqc_crypto_provider, pqc_crypto_provider};
