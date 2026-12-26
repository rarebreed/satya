//! Timestamped HMAC-SHA256 webhook signature verification for Paddle and Stripe.

use satya_session_store::{ct_eq_str, hmac_sha256_hex};

/// Replay window (`5 minutes`) enforced on signed Paddle and Stripe webhooks.
pub const WEBHOOK_REPLAY_TOLERANCE_SECS: i64 = 300;

fn parse_kv_signature_header<'a>(
    header: &'a str,
    delimiter: char,
    ts_key: &str,
    sig_key: &str,
) -> Result<(&'a str, i64, Vec<&'a str>), &'static str> {
    let mut ts_str: Option<&'a str> = None;
    let mut sigs: Vec<&'a str> = Vec::new();
    for part in header.split(delimiter) {
        let trimmed = part.trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key == ts_key && !val.is_empty() {
            ts_str = Some(val);
        } else if key == sig_key && !val.is_empty() {
            sigs.push(val);
        }
    }
    let ts_raw = ts_str.ok_or("Missing timestamp in webhook signature header")?;
    let ts = ts_raw
        .parse::<i64>()
        .map_err(|_| "Invalid timestamp in webhook signature header")?;
    if sigs.is_empty() {
        return Err("Missing HMAC digest in webhook signature header");
    }
    Ok((ts_raw, ts, sigs))
}

struct SignatureScheme {
    delimiter: char,
    ts_key: &'static str,
    sig_key: &'static str,
    join_byte: u8,
}

const PADDLE_SCHEME: SignatureScheme = SignatureScheme {
    delimiter: ';',
    ts_key: "ts",
    sig_key: "h1",
    join_byte: b':',
};

const STRIPE_SCHEME: SignatureScheme = SignatureScheme {
    delimiter: ',',
    ts_key: "t",
    sig_key: "v1",
    join_byte: b'.',
};

fn verify_hmac_timestamped_signature(
    secret: &str,
    header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
    scheme: SignatureScheme,
) -> Result<(), &'static str> {
    let clean_secret = secret.trim();
    if clean_secret.is_empty() {
        return Err("Webhook secret is empty");
    }
    let (ts_raw, ts, sigs) =
        parse_kv_signature_header(header, scheme.delimiter, scheme.ts_key, scheme.sig_key)?;
    if (now_unix_secs - ts).abs() > WEBHOOK_REPLAY_TOLERANCE_SECS {
        return Err("Webhook signature timestamp outside allowed replay window");
    }
    let mut signed = Vec::with_capacity(ts_raw.len() + 1 + raw_body.len());
    signed.extend_from_slice(ts_raw.as_bytes());
    signed.push(scheme.join_byte);
    signed.extend_from_slice(raw_body);
    let expected = hmac_sha256_hex(clean_secret.as_bytes(), &signed);
    if sigs
        .into_iter()
        .any(|candidate| ct_eq_str(&candidate.to_ascii_lowercase(), &expected))
    {
        Ok(())
    } else {
        Err("Webhook HMAC-SHA256 signature verification failed")
    }
}

/// Verifies a Paddle Billing `Paddle-Signature: ts=...;h1=...` header over `{ts}:{raw_body}`.
pub fn verify_paddle_webhook_signature(
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<(), &'static str> {
    verify_hmac_timestamped_signature(secret, signature_header, raw_body, now_unix_secs, PADDLE_SCHEME)
}

/// Verifies a Stripe `Stripe-Signature: t=...,v1=...` header over `{t}.{raw_body}`.
pub fn verify_stripe_webhook_signature(
    secret: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
) -> Result<(), &'static str> {
    verify_hmac_timestamped_signature(secret, signature_header, raw_body, now_unix_secs, STRIPE_SCHEME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paddle_and_stripe_hmac_signatures_verify_and_reject_tamper_or_replay() {
        let body = br#"{"event_id":"evt_1","event_type":"subscription.activated"}"#;
        let now = 1_797_180_000_i64;
        let secret = "whsec_test_satya_secret";

        // Paddle format: ts={ts};h1={hmac(ts + ":" + body)}
        let paddle_msg = [now.to_string().as_bytes(), b":", body].concat();
        let paddle_sig = hmac_sha256_hex(secret.as_bytes(), &paddle_msg);
        let paddle_hdr = format!("ts={now};h1=0000deadbeef;h1={paddle_sig}");
        assert!(verify_paddle_webhook_signature(secret, &paddle_hdr, body, now).is_ok());
        assert!(verify_paddle_webhook_signature(secret, &paddle_hdr, b"{}", now).is_err());
        assert!(
            verify_paddle_webhook_signature(secret, &paddle_hdr, body, now + 301).is_err(),
            "stale timestamp outside 5-min tolerance must fail"
        );

        // Stripe format: t={t},v1={hmac(t + "." + body)}
        let stripe_msg = [now.to_string().as_bytes(), b".", body].concat();
        let stripe_sig = hmac_sha256_hex(secret.as_bytes(), &stripe_msg);
        let stripe_hdr = format!("t={now},v1=deadbeef,v1={stripe_sig}");
        assert!(verify_stripe_webhook_signature(secret, &stripe_hdr, body, now).is_ok());
        assert!(verify_stripe_webhook_signature("wrong", &stripe_hdr, body, now).is_err());
        assert!(
            verify_stripe_webhook_signature(secret, &stripe_hdr, body, now - 305).is_err(),
            "future timestamp outside tolerance must fail"
        );
    }

}
