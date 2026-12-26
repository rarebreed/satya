//! Shared RAII integration test harness ([`TestHarness`]) for `satya-signaling`.
//!
//! Eliminates repetitive temp-directory lifecycle, `StorageConfig` topic-path rewriting,
//! SQLite initialization, user authentication/session creation, and `tower::ServiceExt::oneshot`
//! JSON request boilerplate across all test suites.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::Response;
use satya_schema::{AccountRole, AuthSuccessResponse, Participant, SessionMode, SessionRole};
use satya_session_store::{CreateSessionParams, UserAccount};
use satya_storage::StorageConfig;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;

use satya_signaling::SignalingAppState;
use satya_signaling::build_router;

/// Default response body capture limit for test assertions (`4 MiB`).
const MAX_TEST_BODY_BYTES: usize = 4 * 1024 * 1024;

/// RAII test harness wrapping an isolated temporary data directory, [`SignalingAppState`],
/// and Axum [`Router`]. Automatically removes `temp_dir` on [`Drop`].
pub struct TestHarness {
    /// Unique per-test temp root holding SQLite DBs and topic logs.
    pub temp_dir: PathBuf,
    /// Shared signaling server state.
    pub state: Arc<SignalingAppState>,
    /// Compiled Axum router wired to [`Self::state`].
    pub app: Router,
}

impl Drop for TestHarness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temp_dir);
    }
}

impl TestHarness {
    /// Returns [`StorageConfig::default()`] configured with demo account seeding and dev service
    /// token fallback for integration tests running without library `#[cfg(test)]`.
    #[must_use]
    pub fn default_test_config() -> StorageConfig {
        let mut cfg = StorageConfig::default();
        cfg.auth.seed_demo_accounts = Some(true);
        cfg.ai_gm.allow_dev_service_token_fallback = Some(true);
        cfg
    }

    /// Initializes a [`SignalingAppState`] using `cfg` rooted at `dir`, defaulting cloud mode off
    /// unless `SATYA_CLOUD_MODE` is explicitly set in the environment.
    pub async fn state_with_config(cfg: StorageConfig, dir: &Path) -> Arc<SignalingAppState> {
        let state = SignalingAppState::new(cfg, dir)
            .await
            .expect("SignalingAppState::new");
        if std::env::var_os("SATYA_CLOUD_MODE").is_none() {
            state.auth.set_cloud_mode(false);
        }
        state
    }

    /// Builds an isolated [`StorageConfig`] whose topics and SQLite DB point inside `temp_dir`.
    #[must_use]
    pub fn isolated_config(temp_dir: &Path, db_name: &str) -> StorageConfig {
        let mut cfg = Self::default_test_config();
        for topic_cfg in cfg.topics.values_mut() {
            topic_cfg.local_path = temp_dir
                .join(&topic_cfg.local_path)
                .to_string_lossy()
                .to_string();
        }
        cfg.auth.database_url = temp_dir.join(db_name).to_string_lossy().to_string();
        cfg
    }

    /// Creates a [`TestHarness`] with default [`StorageConfig`] rooted in a fresh temp directory.
    pub async fn new(prefix: &str) -> Self {
        let temp_dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::now_v7()));
        let cfg = Self::isolated_config(&temp_dir, "users_test.db");
        Self::from_dir_and_config(temp_dir, cfg).await
    }

    /// Creates a [`TestHarness`] after letting `configure` customize [`StorageConfig`].
    pub async fn with_config(
        prefix: &str,
        configure: impl FnOnce(&Path, &mut StorageConfig),
    ) -> Self {
        let temp_dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::now_v7()));
        let mut cfg = Self::isolated_config(&temp_dir, "users_test.db");
        configure(&temp_dir, &mut cfg);
        Self::from_dir_and_config(temp_dir, cfg).await
    }

    /// Creates a [`TestHarness`] configured with a deterministic AI GM internal service token.
    pub async fn with_ai_service_secret(prefix: &str, secret: &str) -> Self {
        Self::with_config(prefix, |_, cfg| {
            cfg.ai_gm.service_token = secret.to_string();
        })
        .await
    }

    /// Creates a [`TestHarness`] configured for a specific `campaign_pack` id.
    pub async fn with_campaign_pack(prefix: &str, pack: &str) -> Self {
        Self::with_config(prefix, |_, cfg| {
            cfg.ai_gm.campaign_pack = pack.to_string();
        })
        .await
    }

    async fn from_dir_and_config(temp_dir: PathBuf, cfg: StorageConfig) -> Self {
        let state = Self::state_with_config(cfg, &temp_dir).await;
        let app = build_router(state.clone());
        Self {
            temp_dir,
            state,
            app,
        }
    }

    /// Authenticates an existing/seeded account (e.g. `gm_sean`, `sara_valkyrie`) and resolves its
    /// [`UserAccount`].
    pub async fn authenticate(
        &self,
        username: &str,
        password: &str,
    ) -> (AuthSuccessResponse, UserAccount) {
        let auth = self
            .state
            .auth
            .authenticate_user(username, password)
            .await
            .expect("authenticate_user");
        let user = self
            .state
            .auth
            .verify_auth_token(&auth.auth_token)
            .await
            .expect("verify_auth_token");
        (auth, user)
    }

    /// Registers a brand-new account and resolves its [`UserAccount`], optionally setting `role`.
    pub async fn register_and_login(
        &self,
        username: &str,
        password: &str,
        display_name: &str,
        role: Option<AccountRole>,
    ) -> (AuthSuccessResponse, UserAccount) {
        let mut auth = self
            .state
            .auth
            .register_user(username, password, display_name)
            .await
            .expect("register_user");
        if let Some(target_role) = role
            && target_role != auth.account_role
        {
            self.state
                .auth
                .set_user_account_role(&auth.username, target_role)
                .await
                .expect("set_user_account_role");
            auth.account_role = target_role;
        }
        let user = self
            .state
            .auth
            .verify_auth_token(&auth.auth_token)
            .await
            .expect("verify_auth_token");
        (auth, user)
    }

    /// Creates a TTRPG session via [`CreateSessionParams`] with standard test defaults.
    pub async fn create_session(
        &self,
        creator: &UserAccount,
        session_id: &str,
        session_password: &str,
        role: SessionRole,
        enable_ai_gm: bool,
    ) -> (String, Participant, Vec<Participant>) {
        self.create_session_with(
            creator,
            CreateSessionParams {
                session_id,
                session_password,
                session_mode: SessionMode::Ttrpg,
                role,
                display_name_override: None,
                enable_ai_gm,
                campaign_id: None,
                title: None,
                is_discoverable: true,
                allow_join_requests: true,
            },
        )
        .await
    }

    /// Creates a session via full [`CreateSessionParams`].
    pub async fn create_session_with(
        &self,
        creator: &UserAccount,
        params: CreateSessionParams<'_>,
    ) -> (String, Participant, Vec<Participant>) {
        self.state
            .auth
            .create_session_with_params(creator, params)
            .await
            .expect("create_session_with_params")
    }

    /// Joins `session_id` via `auth.join_session`.
    pub async fn join_session(
        &self,
        user: &UserAccount,
        session_id: &str,
        session_password: &str,
        role: SessionRole,
        display_name_override: Option<&str>,
    ) -> (String, SessionMode, Participant, Vec<Participant>) {
        self.state
            .auth
            .join_session(
                user,
                session_id,
                session_password,
                role,
                display_name_override.map(ToString::to_string),
            )
            .await
            .expect("join_session")
    }

    /// Sends an arbitrary [`Request<Body>`] through [`Self::app`].
    pub async fn request(&self, req: Request<Body>) -> Response {
        self.app.clone().oneshot(req).await.expect("router oneshot")
    }

    /// Sends a JSON or empty-body HTTP request with optional bearer token and collects response bytes.
    pub async fn json_request(
        &self,
        method: &str,
        uri: &str,
        bearer: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Bytes) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(tok) = bearer {
            builder = builder.header("Authorization", format!("Bearer {tok}"));
        }
        let body = match body {
            Some(v) => {
                builder = builder.header("Content-Type", "application/json");
                Body::from(serde_json::to_vec(&v).expect("serialize JSON request"))
            }
            None => Body::empty(),
        };
        let resp = self
            .request(builder.body(body).expect("build HTTP request"))
            .await;
        let status = resp.status();
        let bytes = to_bytes(resp.into_body(), MAX_TEST_BODY_BYTES)
            .await
            .expect("read response body");
        (status, bytes)
    }

    /// Executes `GET {uri}` and deserializes the JSON body.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        uri: &str,
        bearer: Option<&str>,
    ) -> (StatusCode, T) {
        let (status, bytes) = self.json_request("GET", uri, bearer, None).await;
        let parsed = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            panic!(
                "GET {uri} ({status}) JSON decode error {e}: {}",
                String::from_utf8_lossy(&bytes)
            )
        });
        (status, parsed)
    }

    /// Executes `POST {uri}` with JSON `body` and deserializes the JSON response.
    pub async fn post_json<T: DeserializeOwned>(
        &self,
        uri: &str,
        bearer: Option<&str>,
        body: Value,
    ) -> (StatusCode, T) {
        let (status, bytes) = self.json_request("POST", uri, bearer, Some(body)).await;
        let parsed = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            panic!(
                "POST {uri} ({status}) JSON decode error {e}: {}",
                String::from_utf8_lossy(&bytes)
            )
        });
        (status, parsed)
    }

    /// Executes `PATCH {uri}` with JSON `body` and deserializes the JSON response.
    pub async fn patch_json<T: DeserializeOwned>(
        &self,
        uri: &str,
        bearer: Option<&str>,
        body: Value,
    ) -> (StatusCode, T) {
        let (status, bytes) = self.json_request("PATCH", uri, bearer, Some(body)).await;
        let parsed = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            panic!(
                "PATCH {uri} ({status}) JSON decode error {e}: {}",
                String::from_utf8_lossy(&bytes)
            )
        });
        (status, parsed)
    }

    /// Executes `DELETE {uri}` and deserializes the JSON response.
    pub async fn delete_json<T: DeserializeOwned>(
        &self,
        uri: &str,
        bearer: Option<&str>,
    ) -> (StatusCode, T) {
        let (status, bytes) = self.json_request("DELETE", uri, bearer, None).await;
        let parsed = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            panic!(
                "DELETE {uri} ({status}) JSON decode error {e}: {}",
                String::from_utf8_lossy(&bytes)
            )
        });
        (status, parsed)
    }

    /// Asserts `status == expected`, printing UTF-8 `body` on mismatch.
    pub fn assert_status(status: StatusCode, expected: StatusCode, body: &[u8]) {
        assert_eq!(
            status,
            expected,
            "unexpected HTTP status {status} (expected {expected}), body={}",
            String::from_utf8_lossy(body)
        );
    }
}
