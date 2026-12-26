//! Pure HTTP origin parsing and SSRF-hardened provider `base_url` validation shared by
//! `satya-config`, `satya-session-store`, `satya-signaling`, and `satya-py-core`.

use std::net::IpAddr;

use satya_schema::AiProviderKind;

/// Returns `true` when `ip` is an unspecified, link-local, metadata, multicast, or broadcast address.
#[must_use]
pub fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_unspecified()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_broadcast()
                || (v4.octets()[0] == 169 && v4.octets()[1] == 254)
        }
        IpAddr::V6(v6) => {
            v6.is_unspecified() || v6.is_multicast() || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Returns `true` when `ip` is loopback, RFC1918/ULA private, or otherwise disallowed.
#[must_use]
pub fn is_private_or_loopback_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || is_disallowed_ip(ip),
        IpAddr::V6(v6) => {
            v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00 || is_disallowed_ip(ip)
        }
    }
}

/// Extracts `(scheme, host_lower, scheme_and_authority)` from an `http://` or `https://` URL.
pub fn parse_http_origin(raw_url: &str) -> Result<(String, String, String), String> {
    let trimmed = raw_url.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("URL cannot be empty or contain whitespace/control characters".to_string());
    }
    let (scheme, after_scheme) = if let Some(rest) = trimmed.strip_prefix("https://") {
        ("https".to_string(), rest)
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        ("http".to_string(), rest)
    } else {
        return Err("URL must use http:// or https:// scheme".to_string());
    };

    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("Invalid URL authority".to_string());
    }
    let host = if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or("").to_ascii_lowercase()
    } else {
        authority
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    if host.is_empty() {
        return Err("URL host cannot be empty".to_string());
    }
    let origin = format!("{scheme}://{authority}");
    Ok((scheme, host, origin))
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

/// Validates a BYOK AI GM provider `base_url` against SSRF rules and `allowed_provider_base_urls`,
/// returning `(is_custom_endpoint, normalized_url)`.
///
/// When `allow_loopback_for_custom` is `true` (used by Python local BYOK runners when an explicit
/// user `api_key` is provided), loopback cloud proxy endpoints are permitted and flagged as custom.
pub fn validate_provider_base_url_with_policy(
    provider: &str,
    raw_url: &str,
    default_ollama_url: &str,
    allowed_provider_base_urls: &[String],
    allow_loopback_for_custom: bool,
) -> Result<(bool, String), String> {
    let (scheme, host, origin) = parse_http_origin(raw_url)?;
    if let Ok(ip) = host.parse::<IpAddr>()
        && is_disallowed_ip(ip)
    {
        return Err(format!(
            "Untrusted provider base_url host '{host}'; link-local/metadata addresses are forbidden"
        ));
    }

    let trimmed_url = raw_url.trim().trim_end_matches('/').to_string();
    let in_allowlist = allowed_provider_base_urls.iter().any(|allowed| {
        let norm = allowed.trim().trim_end_matches('/');
        !norm.is_empty() && norm.eq_ignore_ascii_case(&origin)
    });

    let provider_kind = AiProviderKind::from_code_str(provider);
    if provider_kind == Some(AiProviderKind::Ollama) {
        let matches_default = parse_http_origin(default_ollama_url)
            .is_ok_and(|(_, _, def_origin)| def_origin.eq_ignore_ascii_case(&origin));
        if in_allowlist || is_loopback_host(&host) || matches_default {
            return Ok((false, trimmed_url));
        }
        return Err(format!(
            "Untrusted Ollama base_url host '{host}'; only loopback, configured ollama_base_url, or allowed_provider_base_urls are permitted"
        ));
    }

    if let Some(expected_host) = provider_kind.and_then(AiProviderKind::official_https_host)
        && scheme == "https"
        && host == expected_host
    {
        return Ok((false, trimmed_url));
    }

    if in_allowlist || (allow_loopback_for_custom && is_loopback_host(&host)) {
        return Ok((true, trimmed_url));
    }

    if let Ok(ip) = host.parse::<IpAddr>()
        && is_private_or_loopback_ip(ip)
    {
        return Err(format!(
            "Untrusted provider base_url host '{host}'; private/loopback cloud endpoints require explicit allowlisting"
        ));
    }

    let norm_provider = provider.trim().to_ascii_lowercase();
    Err(format!(
        "Untrusted provider base_url '{origin}' for provider '{norm_provider}'; add it to allowed_provider_base_urls to permit"
    ))
}

/// Validates a BYOK AI GM provider `base_url` against strict server-side SSRF rules.
pub fn validate_provider_base_url(
    provider: &str,
    raw_url: &str,
    default_ollama_url: &str,
    allowed_provider_base_urls: &[String],
) -> Result<String, String> {
    validate_provider_base_url_with_policy(
        provider,
        raw_url,
        default_ollama_url,
        allowed_provider_base_urls,
        false,
    )
    .map(|(_, normalized)| normalized)
}
