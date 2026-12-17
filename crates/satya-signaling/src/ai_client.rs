//! Pooled internal HTTP client (`AiServiceClient`), typed dispatch errors, and shared AI provider
//! resolution for FastAPI LangGraph services (`/internal/ai-gm/*`, `/internal/ai-player/*`) and
//! Google Workspace API fetches.

use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use satya_schema::{AiGmTurnTriggerRequest, AiPlayerTurnTriggerRequest, AiProviderKind};
use satya_session_store::{SessionAiGmVault, validation::parse_http_origin};
use serde::Serialize;
use serde_json::json;
use thiserror::Error;

use crate::state::SignalingAppState;

/// Authenticated loopback TLS metadata advertised by `satya-server` on internal AI bridge requests.
#[derive(Clone, Debug)]
pub struct SignalingTlsHint {
    /// Listening TCP port of `satya-server` on loopback (`127.0.0.1`).
    pub port: u16,
    /// Base64-encoded public DER bytes of the server's leaf TLS certificate.
    pub leaf_cert_der_b64: String,
}

/// Returns `true` if `host` is a known cloud instance metadata hostname (GCP, AWS, Azure, etc.).
#[must_use]
pub fn is_blocked_metadata_hostname(host: &str) -> bool {
    let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
    matches!(
        clean.as_str(),
        "metadata" | "metadata.google.internal" | "metadata.goog" | "instance-data"
    ) || clean.ends_with(".google.internal")
}

/// Returns `true` if `ip` (after canonicalizing IPv4-mapped IPv6 addresses) must be blocked
/// by outbound SSRF protections.
#[must_use]
pub fn is_ssrf_blocked_ip(ip: IpAddr, allow_loopback: bool) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            let is_cgnat = oct[0] == 100 && (64..=127).contains(&oct[1]);
            let is_benchmark = oct[0] == 198 && (18..=19).contains(&oct[1]);
            let is_future_reserved = oct[0] >= 240;
            if v4.is_unspecified()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_documentation()
                || oct[0] == 0
                || is_cgnat
                || is_benchmark
                || is_future_reserved
            {
                return true;
            }
            if !allow_loopback && (v4.is_loopback() || v4.is_private()) {
                return true;
            }
            false
        }
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            let seg0 = seg[0];
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            let is_ula = (seg0 & 0xfe00) == 0xfc00;
            let is_nat64 = seg0 == 0x0064 && seg[1] == 0xff9b;
            let is_6to4 = seg0 == 0x2002;
            if v6.is_unspecified() || v6.is_multicast() || is_link_local || is_nat64 || is_6to4 {
                return true;
            }
            if !allow_loopback && (v6.is_loopback() || is_ula) {
                return true;
            }
            false
        }
    }
}

/// DNS-rebinding-resistant resolver attached to [`AiServiceClient`].
///
/// Validates all resolved socket IP addresses at connect time so hostnames cannot pass URL
/// validation on a public IP and then rebind to `169.254.169.254` or internal VPC addresses.
#[derive(Debug, Clone)]
pub struct SafeDnsResolver {
    allowed_private_hosts: Arc<HashSet<String>>,
}

impl SafeDnsResolver {
    /// Builds a strict external-only [`SafeDnsResolver`] that unconditionally blocks loopback,
    /// private, link-local, and metadata IP addresses (used for Cloudflare TURN, Resend/SendGrid, etc.).
    #[must_use]
    pub fn external_only() -> Self {
        Self {
            allowed_private_hosts: Arc::new(HashSet::new()),
        }
    }

    /// Builds a [`SafeDnsResolver`] allowing loopback and any hosts listed in
    /// `SATYA_ALLOW_PRIVATE_AI_HOSTS` (comma-separated).
    #[must_use]
    pub fn from_env() -> Self {
        let mut hosts = HashSet::from([
            "localhost".to_string(),
            "127.0.0.1".to_string(),
            "::1".to_string(),
        ]);
        if let Ok(extra) = std::env::var("SATYA_ALLOW_PRIVATE_AI_HOSTS") {
            for entry in extra.split(',') {
                let clean = entry.trim().trim_end_matches('.').to_ascii_lowercase();
                if !clean.is_empty() && !is_blocked_metadata_hostname(&clean) {
                    hosts.insert(clean);
                }
            }
        }
        Self {
            allowed_private_hosts: Arc::new(hosts),
        }
    }
}

impl Resolve for SafeDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().trim().trim_end_matches('.').to_ascii_lowercase();
        let allowed_private = self.allowed_private_hosts.clone();
        Box::pin(async move {
            if is_blocked_metadata_hostname(&host) {
                return Err(Box::new(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("SSRF blocked cloud metadata host '{host}'"),
                )) as Box<dyn std::error::Error + Send + Sync>);
            }
            let allow_loopback = allowed_private.contains(&host);
            let resolved: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?
                .collect();
            if resolved.is_empty() {
                return Err(Box::new(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("DNS resolution returned no addresses for '{host}'"),
                )) as Box<dyn std::error::Error + Send + Sync>);
            }
            for addr in &resolved {
                if is_ssrf_blocked_ip(addr.ip(), allow_loopback) {
                    return Err(Box::new(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        format!(
                            "SSRF blocked resolved address '{}' for host '{host}'",
                            addr.ip()
                        ),
                    )) as Box<dyn std::error::Error + Send + Sync>);
                }
            }
            let iter: Addrs = Box::new(resolved.into_iter());
            Ok(iter)
        })
    }
}

/// Reusable HTTP connection-pooled client for calling Python FastAPI AI GM / AI Player endpoints
/// and external REST APIs (Cloudflare TURN, Google Workspace) without rebuilding TLS pools per request.
#[derive(Clone)]
pub struct AiServiceClient {
    http: Client,
    external_http: Client,
    signaling_tls: Option<SignalingTlsHint>,
}

impl Default for AiServiceClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Request transport options for [`AiServiceClient::post_internal_json`].
pub struct InternalPostOptions<'a> {
    pub service_url: &'a str,
    pub path: &'a str,
    pub service_token: &'a str,
    pub ephemeral_api_key: Option<&'a str>,
    pub trace_headers: Option<(&'a str, &'a str, &'a str)>,
    pub timeout: Duration,
}

impl AiServiceClient {
    /// Builds pooled HTTP/TLS clients once at server startup with PQ TLS 1.3 and SSRF protections.
    #[must_use]
    pub fn new() -> Self {
        crate::tls::install_pqc_crypto_provider();
        let http = Client::builder()
            .dns_resolver(Arc::new(SafeDnsResolver::from_env()))
            .redirect(reqwest::redirect::Policy::none())
            .min_tls_version(reqwest::tls::Version::TLS_1_3)
            .pool_max_idle_per_host(16)
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| Client::new());
        let external_http = Client::builder()
            .dns_resolver(Arc::new(SafeDnsResolver::external_only()))
            .redirect(reqwest::redirect::Policy::none())
            .min_tls_version(reqwest::tls::Version::TLS_1_3)
            .pool_max_idle_per_host(8)
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            http,
            external_http,
            signaling_tls: None,
        }
    }

    /// Configures loopback native TLS callback metadata advertised on internal AI service requests.
    pub fn set_signaling_tls_hint(&mut self, port: u16, leaf_cert_der_b64: String) {
        self.signaling_tls = Some(SignalingTlsHint {
            port,
            leaf_cert_der_b64,
        });
    }

    /// Returns a reference to the shared pooled `reqwest::Client` (allows configured local AI hosts).
    #[must_use]
    pub fn inner(&self) -> &Client {
        &self.http
    }

    /// Returns a reference to the strict external-only TLS 1.3 `reqwest::Client` (blocks all loopback/private IPs).
    #[must_use]
    pub fn external(&self) -> &Client {
        &self.external_http
    }

    fn validate_endpoint_literal_ip(endpoint: &str) -> Result<(), AiDispatchError> {
        if let Ok((_, host, _)) = parse_http_origin(endpoint) {
            if is_blocked_metadata_hostname(&host) {
                return Err(AiDispatchError::Transport {
                    endpoint: endpoint.to_string(),
                    detail: format!("SSRF blocked metadata host '{host}'"),
                });
            }
            if let Ok(ip) = host.parse::<IpAddr>()
                && is_ssrf_blocked_ip(ip, true)
            {
                return Err(AiDispatchError::Transport {
                    endpoint: endpoint.to_string(),
                    detail: format!("SSRF blocked literal IP '{ip}'"),
                });
            }
        }
        Ok(())
    }

    /// Normalizes `{service_url}{path}` ensuring an `http://` or `https://` scheme prefix.
    #[must_use]
    pub fn build_internal_url(service_url: &str, path: &str) -> String {
        let base = service_url.trim().trim_end_matches('/');
        let rel = path.trim_start_matches('/');
        if base.starts_with("http://") || base.starts_with("https://") {
            format!("{base}/{rel}")
        } else {
            format!("http://{base}/{rel}")
        }
    }

    /// Posts `payload` as JSON to `{service_url}{path}` with per-request connect/total deadlines,
    /// bearer auth, optional BYOK `X-Satya-Provider-Key`, and W3C trace headers.
    pub async fn post_internal_json<T: Serialize + ?Sized>(
        &self,
        opts: &InternalPostOptions<'_>,
        payload: &T,
    ) -> Result<reqwest::Response, AiDispatchError> {
        let endpoint = Self::build_internal_url(opts.service_url, opts.path);
        Self::validate_endpoint_literal_ip(&endpoint)?;
        let mut builder = self
            .http
            .post(&endpoint)
            .timeout(opts.timeout)
            .bearer_auth(opts.service_token.trim())
            .json(payload);

        if let Some(k) = opts.ephemeral_api_key.filter(|s| !s.trim().is_empty()) {
            builder = builder.header("X-Satya-Provider-Key", k.trim());
        }
        if let Some((tid, psid, lid)) = opts.trace_headers {
            if !tid.is_empty() && !psid.is_empty() {
                builder = builder.header("traceparent", format!("00-{tid}-{psid}-01"));
            }
            if !lid.is_empty() {
                builder = builder.header("X-Satya-Lineage-Id", lid);
            }
        }
        if let Some(tls) = self.signaling_tls.as_ref() {
            builder = builder
                .header("X-Satya-Signaling-Tls", "1")
                .header("X-Satya-Signaling-Port", tls.port.to_string());
            if !tls.leaf_cert_der_b64.is_empty() && tls.leaf_cert_der_b64.len() <= 12_288 {
                builder = builder.header("X-Satya-Signaling-Cert-B64", &tls.leaf_cert_der_b64);
            }
        }

        let resp = builder.send().await.map_err(|err| {
            if err.is_timeout() {
                AiDispatchError::TimedOut {
                    endpoint: endpoint.clone(),
                    timeout_secs: opts.timeout.as_secs().max(1),
                }
            } else {
                AiDispatchError::Transport {
                    endpoint: endpoint.clone(),
                    detail: err.to_string(),
                }
            }
        })?;

        if !resp.status().is_success() {
            return Err(AiDispatchError::BadStatus {
                endpoint,
                status: resp.status().as_u16(),
            });
        }
        Ok(resp)
    }

    /// Performs an authenticated `GET` request to `{service_url}{path}` using the shared pooled client.
    pub async fn get_internal_json(
        &self,
        service_url: &str,
        path: &str,
        service_token: &str,
        timeout: Duration,
    ) -> Result<serde_json::Value, AiDispatchError> {
        let endpoint = Self::build_internal_url(service_url, path);
        Self::validate_endpoint_literal_ip(&endpoint)?;
        let resp = self
            .http
            .get(&endpoint)
            .timeout(timeout)
            .bearer_auth(service_token.trim())
            .send()
            .await
            .map_err(|err| {
                if err.is_timeout() {
                    AiDispatchError::TimedOut {
                        endpoint: endpoint.clone(),
                        timeout_secs: timeout.as_secs().max(1),
                    }
                } else {
                    AiDispatchError::Transport {
                        endpoint: endpoint.clone(),
                        detail: err.to_string(),
                    }
                }
            })?;
        if !resp.status().is_success() {
            return Err(AiDispatchError::BadStatus {
                endpoint,
                status: resp.status().as_u16(),
            });
        }
        resp.json::<serde_json::Value>()
            .await
            .map_err(|err| AiDispatchError::InvalidBody(err.to_string()))
    }

    /// Sends a typed [`AiGmTurnTriggerRequest`] to `/internal/ai-gm/events`.
    pub async fn dispatch_ai_gm_event(
        &self,
        service_url: &str,
        service_token: &str,
        ephemeral_api_key: Option<&str>,
        payload: &AiGmTurnTriggerRequest,
        request_timeout_secs: u64,
    ) -> Result<(), AiDispatchError> {
        let effective_secs = std::env::var("SATYA_AI_GM_REQUEST_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(request_timeout_secs)
            .max(1);
        let trace = Some((
            payload.trace_id.as_deref().unwrap_or(""),
            payload.parent_span_id.as_deref().unwrap_or(""),
            payload
                .lineage_id
                .as_deref()
                .unwrap_or(payload.trigger_event_id.as_str()),
        ));
        self.post_internal_json(
            &InternalPostOptions {
                service_url,
                path: "/internal/ai-gm/events",
                service_token,
                ephemeral_api_key,
                trace_headers: trace,
                timeout: Duration::from_secs(effective_secs),
            },
            payload,
        )
        .await?;
        Ok(())
    }

    /// Sends a typed [`AiPlayerTurnTriggerRequest`] to `/internal/ai-player/events`.
    pub async fn dispatch_ai_player_turn(
        &self,
        service_url: &str,
        service_token: &str,
        ephemeral_api_key: Option<&str>,
        payload: &AiPlayerTurnTriggerRequest,
        request_timeout_secs: u64,
    ) -> Result<(), AiDispatchError> {
        self.post_internal_json(
            &InternalPostOptions {
                service_url,
                path: "/internal/ai-player/events",
                service_token,
                ephemeral_api_key,
                trace_headers: None,
                timeout: Duration::from_secs(request_timeout_secs.max(1)),
            },
            payload,
        )
        .await?;
        Ok(())
    }
}

/// Typed dispatch error replacing string-matching (`err.contains("Timed out")`).
#[derive(Debug, Error)]
pub enum AiDispatchError {
    /// Request exceeded its configured response timeout.
    #[error("Timed out after {timeout_secs}s awaiting response from AI service at {endpoint}")]
    TimedOut {
        /// Target URL that timed out.
        endpoint: String,
        /// Timeout seconds enforced.
        timeout_secs: u64,
    },

    /// TCP/TLS transport failure (connection refused, DNS, reset).
    #[error("Connection to AI service at {endpoint} failed: {detail}")]
    Transport {
        /// Target URL.
        endpoint: String,
        /// Underlying transport failure description.
        detail: String,
    },

    /// AI service returned non-2xx HTTP status.
    #[error("AI service at {endpoint} returned non-2xx response: {status}")]
    BadStatus {
        /// Target URL.
        endpoint: String,
        /// HTTP status code.
        status: u16,
    },

    /// AI service returned unparseable JSON body.
    #[error("Invalid JSON response from AI service: {0}")]
    InvalidBody(String),
}

impl AiDispatchError {
    /// Returns `true` when the dispatch failed due to a read/request timeout.
    #[must_use]
    pub fn is_timeout(&self) -> bool {
        matches!(self, Self::TimedOut { .. })
    }
}

/// Resolved effective `(provider, model_id, vision_model_id, temperature, persona_id, base_url, ephemeral_api_key)`
/// combining any live session BYOK [`SessionAiGmVault`] with configured server defaults.
#[derive(Clone)]
pub struct ResolvedAiProviderConfig {
    /// Typed LLM provider kind (`ollama`, `openai`, `anthropic`, `google_genai`).
    pub provider: AiProviderKind,
    /// Primary model identifier.
    pub model_id: String,
    /// Optional vision model identifier.
    pub vision_model_id: Option<String>,
    /// Sampling temperature.
    pub temperature: f32,
    /// Persona prompt identifier.
    pub persona_id: String,
    /// Effective HTTP/HTTPS endpoint base URL (`ollama_base_url` when local Ollama).
    pub base_url: Option<String>,
    /// Ephemeral volatile BYOK API key (zeroized on drop, never logged or persisted).
    pub ephemeral_api_key: Option<zeroize::Zeroizing<String>>,
}

impl ResolvedAiProviderConfig {
    /// Returns the volatile BYOK API key as `&str`, if present.
    #[must_use]
    pub fn ephemeral_api_key_str(&self) -> Option<&str> {
        self.ephemeral_api_key.as_ref().map(|z| z.as_str())
    }
}

impl std::fmt::Debug for ResolvedAiProviderConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolvedAiProviderConfig")
            .field("provider", &self.provider)
            .field("model_id", &self.model_id)
            .field("vision_model_id", &self.vision_model_id)
            .field("temperature", &self.temperature)
            .field("persona_id", &self.persona_id)
            .field("base_url", &self.base_url)
            .field(
                "ephemeral_api_key",
                &self.ephemeral_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

/// Resolves the active session AI provider configuration from `vault_opt` + `state.storage.config().ai_gm`.
#[must_use]
pub fn resolve_session_ai_provider_config(
    state: &SignalingAppState,
    vault_opt: Option<&SessionAiGmVault>,
) -> ResolvedAiProviderConfig {
    let ai_cfg = &state.storage.config().ai_gm;
    let provider = vault_opt.map(|v| v.provider).unwrap_or_else(|| {
        AiProviderKind::from_code_str(&ai_cfg.default_provider).unwrap_or_default()
    });
    let model_id = vault_opt
        .map(|v| v.model_id.clone())
        .unwrap_or_else(|| ai_cfg.reasoning_model.clone());
    let vision_model_id = vault_opt
        .and_then(|v| v.vision_model_id.clone())
        .or_else(|| {
            if provider.code() == ai_cfg.default_provider {
                Some(ai_cfg.vision_model.clone())
            } else {
                Some(model_id.clone())
            }
        });
    let temperature = vault_opt
        .map(|v| v.temperature)
        .unwrap_or(ai_cfg.temperature);
    let persona_id = vault_opt
        .map(|v| v.persona_id.clone())
        .unwrap_or_else(|| ai_cfg.persona_id.clone());
    let base_url = vault_opt.and_then(|v| v.base_url.clone()).or_else(|| {
        if provider == AiProviderKind::Ollama {
            Some(ai_cfg.ollama_base_url.clone())
        } else {
            None
        }
    });
    let ephemeral_api_key = vault_opt.and_then(|v| v.api_key.clone());

    ResolvedAiProviderConfig {
        provider,
        model_id,
        vision_model_id,
        temperature,
        persona_id,
        base_url,
        ephemeral_api_key,
    }
}

/// Validates and sanitizes an optional BYOK provider base URL against official provider HTTPS origins,
/// loopback Ollama, or operator allowlists, returning `(normalized_base_url, safe_origin_host)`.
pub fn is_valid_http_origin(raw: &str) -> bool {
    parse_http_origin(raw).is_ok()
}

/// Serializes the standard `{ ok: false, provider, model_id, ... }` status body for AI config
/// verification/usage fallbacks.
#[must_use]
pub fn ai_config_offline_payload(
    cfg: &ResolvedAiProviderConfig,
    detail: impl Into<String>,
) -> serde_json::Value {
    let has_api_key = cfg
        .ephemeral_api_key_str()
        .is_some_and(|k| !k.trim().is_empty());
    json!({
        "ok": false,
        "provider": cfg.provider.code(),
        "model_id": cfg.model_id,
        "has_api_key": has_api_key,
        "key_source": if has_api_key { "session_byok" } else { "none" },
        "detail": detail.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn capture_request_headers(client: &AiServiceClient) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral listener");
        let addr = listener.local_addr().expect("local addr");

        let server_task = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept conn");
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.expect("read request");
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let resp = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
            let _ = sock.write_all(resp.as_bytes()).await;
            req
        });

        let url = format!("http://{addr}");
        let body = json!({ "ping": true });
        client
            .post_internal_json(
                &InternalPostOptions {
                    service_url: &url,
                    path: "/internal/ai-gm/events",
                    service_token: "tok",
                    ephemeral_api_key: None,
                    trace_headers: None,
                    timeout: Duration::from_secs(5),
                },
                &body,
            )
            .await
            .expect("post_internal_json succeeds");

        server_task.await.expect("server task finishes")
    }

    #[tokio::test]
    async fn post_internal_json_emits_tls_hint_headers_only_when_configured() {
        let plain_client = AiServiceClient::new();
        let plain_req = capture_request_headers(&plain_client).await.to_lowercase();
        assert!(!plain_req.contains("x-satya-signaling-tls:"));
        assert!(!plain_req.contains("x-satya-signaling-port:"));
        assert!(!plain_req.contains("x-satya-signaling-cert-b64:"));

        let mut tls_client = AiServiceClient::new();
        tls_client.set_signaling_tls_hint(3443, "AQID".to_string());
        let tls_req = capture_request_headers(&tls_client).await.to_lowercase();
        assert!(tls_req.contains("x-satya-signaling-tls: 1\r\n"));
        assert!(tls_req.contains("x-satya-signaling-port: 3443\r\n"));
        assert!(tls_req.contains("x-satya-signaling-cert-b64: aqid\r\n"));
    }

    #[test]
    fn ssrf_guard_blocks_metadata_link_local_cgnat_and_ipv4_mapped_addresses() {
        let metadata: IpAddr = "169.254.169.254".parse().unwrap();
        let mapped_metadata: IpAddr = "::ffff:169.254.169.254".parse().unwrap();
        let v6_ll: IpAddr = "fe80::1".parse().unwrap();
        let cgnat: IpAddr = "100.64.0.1".parse().unwrap();
        let unspec: IpAddr = "0.0.0.0".parse().unwrap();
        let priv_10: IpAddr = "10.0.0.5".parse().unwrap();
        let mapped_priv: IpAddr = "::ffff:192.168.1.10".parse().unwrap();
        let loopback: IpAddr = "127.0.0.1".parse().unwrap();
        let public_ip: IpAddr = "142.250.80.46".parse().unwrap();

        assert!(is_ssrf_blocked_ip(metadata, true));
        assert!(is_ssrf_blocked_ip(mapped_metadata, true));
        assert!(is_ssrf_blocked_ip(v6_ll, true));
        assert!(is_ssrf_blocked_ip(cgnat, true));
        assert!(is_ssrf_blocked_ip(unspec, true));

        assert!(is_ssrf_blocked_ip(priv_10, false));
        assert!(is_ssrf_blocked_ip(mapped_priv, false));
        assert!(is_ssrf_blocked_ip(loopback, false));
        assert!(!is_ssrf_blocked_ip(loopback, true));
        assert!(!is_ssrf_blocked_ip(public_ip, false));

        assert!(is_blocked_metadata_hostname("metadata.google.internal"));
        assert!(is_blocked_metadata_hostname("foo.google.internal."));
        assert!(is_blocked_metadata_hostname("metadata"));
        assert!(!is_blocked_metadata_hostname("api.openai.com"));
    }
}
