//! Unified SQLite schema initialization (all 19 tables), `DbEnum<T: CodedEnum>` sqlx adapter,
//! [`SessionHistoryEventKind`], [`SqliteRowExt`], and typed database row helpers.

use satya_schema::{CodedEnum, define_wire_enum};
use serde::de::DeserializeOwned;
use sqlx::{
    Decode, Encode, Row, Sqlite, SqlitePool, Type,
    encode::IsNull,
    error::BoxDynError,
    sqlite::{SqliteArgumentValue, SqliteRow, SqliteTypeInfo, SqliteValueRef},
};

define_wire_enum! {
    /// Persisted discriminator inside the `session_event_history.event_kind` column.
    #[derive(Default)]
    pub enum SessionHistoryEventKind [count = 2] {
        #[default]
        Chat => ("CHAT", "Chat Message"),
        Mechanics => ("MECHANICS", "TTRPG Mechanics Roll"),
    }
}

/// Generic `sqlx` wrapper adapting any [`satya_schema::CodedEnum`] to `TEXT` columns via its
/// canonical [`CodedEnum::code`] and [`CodedEnum::from_code_str`] representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DbEnum<T>(pub T);

impl<T: CodedEnum> DbEnum<T> {
    /// Consumes the wrapper and returns the inner typed enum.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Type<Sqlite> for DbEnum<T> {
    fn type_info() -> SqliteTypeInfo {
        <String as Type<Sqlite>>::type_info()
    }

    fn compatible(ty: &SqliteTypeInfo) -> bool {
        <String as Type<Sqlite>>::compatible(ty)
    }
}

impl<'q, T: CodedEnum> Encode<'q, Sqlite> for DbEnum<T> {
    fn encode_by_ref(
        &self,
        args: &mut Vec<SqliteArgumentValue<'q>>,
    ) -> Result<IsNull, BoxDynError> {
        args.push(SqliteArgumentValue::Text(self.0.code().into()));
        Ok(IsNull::No)
    }
}

impl<'r, T: CodedEnum + Default> Decode<'r, Sqlite> for DbEnum<T> {
    fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        let s = <&str as Decode<'r, Sqlite>>::decode(value)?;
        Ok(Self(T::from_code_str(s).unwrap_or_default()))
    }
}

/// Ergonomic typed accessors over `sqlx::sqlite::SqliteRow` eliminating repetitive `i64 != 0`,
/// `serde_json::from_str`, and string-enum parsing boilerplate.
pub trait SqliteRowExt {
    /// Reads an integer boolean column (`0` -> `false`, non-zero -> `true`), defaulting to `default`.
    fn get_bool(&self, col: &str, default: bool) -> bool;

    /// Reads a required `TEXT` column and parses `T` via `CodedEnum::from_code_str`, returning `None` if absent.
    fn get_enum<T: CodedEnum>(&self, col: &str) -> Option<T>;

    /// Reads a `TEXT` column and parses `T` via `CodedEnum::from_code_str`, falling back to `default`.
    fn get_enum_or<T: CodedEnum>(&self, col: &str, default: T) -> T;

    /// Reads an optional non-empty string column (converting `NULL` or whitespace-only to `None`).
    fn get_opt_nonempty_str(&self, col: &str) -> Option<String>;

    /// Reads a JSON `TEXT` column and deserializes `T`.
    fn get_json<T: DeserializeOwned>(&self, col: &str) -> Option<T>;
}

impl SqliteRowExt for SqliteRow {
    fn get_bool(&self, col: &str, default: bool) -> bool {
        self.try_get::<i64, _>(col)
            .map(|v| v != 0)
            .unwrap_or(default)
    }

    fn get_enum<T: CodedEnum>(&self, col: &str) -> Option<T> {
        let raw = self.try_get::<String, _>(col).ok()?;
        T::from_code_str(&raw)
    }

    fn get_enum_or<T: CodedEnum>(&self, col: &str, default: T) -> T {
        self.get_enum(col).unwrap_or(default)
    }

    fn get_opt_nonempty_str(&self, col: &str) -> Option<String> {
        self.try_get::<Option<String>, _>(col)
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
    }

    fn get_json<T: DeserializeOwned>(&self, col: &str) -> Option<T> {
        let raw = self.try_get::<Option<String>, _>(col).ok().flatten()?;
        serde_json::from_str::<T>(&raw).ok()
    }
}

/// Initializes all 19 Satya SQLite tables, indexes, and idempotent column migrations once at
/// pool startup so request paths never run ad-hoc DDL.
pub async fn init_schema(db_pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            user_id       TEXT PRIMARY KEY NOT NULL,
            username      TEXT UNIQUE NOT NULL,
            display_name  TEXT NOT NULL,
            email         TEXT,
            password_hash TEXT NOT NULL,
            account_role  TEXT NOT NULL DEFAULT 'USER',
            created_at_us INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS characters (
            character_id        TEXT PRIMARY KEY NOT NULL,
            owner_user_id       TEXT NOT NULL,
            character_name      TEXT NOT NULL,
            version             INTEGER NOT NULL DEFAULT 1,
            verification_status TEXT NOT NULL DEFAULT 'VERIFIED_OFFICIAL',
            content_sha256      TEXT NOT NULL,
            signature_hex       TEXT,
            sheet_json          TEXT NOT NULL,
            created_at_us       INTEGER NOT NULL,
            updated_at_us       INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_characters_owner ON characters(owner_user_id);
        CREATE TABLE IF NOT EXISTS character_assets (
            asset_id      TEXT PRIMARY KEY NOT NULL,
            character_id  TEXT NOT NULL,
            owner_user_id TEXT NOT NULL,
            asset_kind    TEXT NOT NULL,
            filename      TEXT NOT NULL,
            mime_type     TEXT NOT NULL,
            sha256_hex    TEXT NOT NULL,
            size_bytes    INTEGER NOT NULL,
            blob_data     BLOB NOT NULL,
            created_at_us INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_character_assets_char ON character_assets(character_id);
        CREATE TABLE IF NOT EXISTS gm_documents (
            doc_id                TEXT PRIMARY KEY NOT NULL,
            session_id            TEXT NOT NULL,
            campaign_tag          TEXT NOT NULL,
            uploader_user_id      TEXT NOT NULL,
            uploader_display_name TEXT NOT NULL,
            title                 TEXT NOT NULL,
            source_kind           TEXT NOT NULL,
            google_file_id        TEXT,
            sanitized_content     TEXT NOT NULL,
            char_count            INTEGER NOT NULL,
            safety_flagged        INTEGER NOT NULL DEFAULT 0,
            created_at_us         INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_gm_docs_campaign ON gm_documents(campaign_tag, session_id);
        CREATE TABLE IF NOT EXISTS gm_memories (
            memory_id           TEXT PRIMARY KEY NOT NULL,
            session_id          TEXT NOT NULL,
            campaign_tag        TEXT NOT NULL,
            author_user_id      TEXT NOT NULL,
            author_display_name TEXT NOT NULL,
            category            TEXT NOT NULL,
            title               TEXT NOT NULL,
            content             TEXT NOT NULL,
            is_pinned           INTEGER NOT NULL DEFAULT 0,
            is_persistent       INTEGER NOT NULL DEFAULT 1,
            updated_at_us       INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_gm_memories_campaign ON gm_memories(campaign_tag, session_id);
        CREATE TABLE IF NOT EXISTS session_combat_state (
            session_id    TEXT PRIMARY KEY NOT NULL,
            state_json    TEXT NOT NULL,
            updated_at_us INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS auth_tokens (
            token         TEXT PRIMARY KEY NOT NULL,
            user_id       TEXT NOT NULL,
            created_at_us INTEGER NOT NULL,
            expires_at_us INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS campaigns (
            campaign_id     TEXT PRIMARY KEY NOT NULL,
            owner_user_id   TEXT NOT NULL,
            slug            TEXT NOT NULL,
            title           TEXT NOT NULL,
            description     TEXT NOT NULL DEFAULT '',
            setting_pack    TEXT NOT NULL DEFAULT 'awakened',
            is_discoverable INTEGER NOT NULL DEFAULT 1,
            is_archived     INTEGER NOT NULL DEFAULT 0,
            created_at_us   INTEGER NOT NULL,
            updated_at_us   INTEGER NOT NULL,
            UNIQUE(owner_user_id, slug COLLATE NOCASE)
        );
        CREATE INDEX IF NOT EXISTS idx_campaigns_owner ON campaigns(owner_user_id, updated_at_us DESC);
        CREATE TABLE IF NOT EXISTS saved_sessions (
            session_id          TEXT PRIMARY KEY NOT NULL,
            password_hash       TEXT NOT NULL,
            session_mode        TEXT NOT NULL,
            host_user_id        TEXT NOT NULL,
            owner_user_id       TEXT,
            campaign_id         TEXT,
            title               TEXT,
            is_discoverable     INTEGER NOT NULL DEFAULT 1,
            allow_join_requests INTEGER NOT NULL DEFAULT 1,
            campaign_tag        TEXT NOT NULL,
            enable_ai_gm        INTEGER NOT NULL DEFAULT 0,
            ai_provider_json    TEXT,
            active_map_json     TEXT,
            created_at_us       INTEGER NOT NULL,
            updated_at_us       INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS session_join_requests (
            request_id             TEXT PRIMARY KEY NOT NULL,
            request_kind           TEXT NOT NULL DEFAULT 'JOIN_SESSION',
            session_id             TEXT NOT NULL,
            proposed_session_title TEXT,
            proposed_session_mode  TEXT,
            proposed_enable_ai_gm  INTEGER NOT NULL DEFAULT 0,
            campaign_id            TEXT,
            owner_user_id          TEXT NOT NULL,
            requester_user_id      TEXT NOT NULL,
            requester_username     TEXT NOT NULL,
            requester_display_name TEXT NOT NULL,
            requested_role         TEXT NOT NULL,
            message                TEXT,
            status                 TEXT NOT NULL,
            approval_token         TEXT,
            decision_note          TEXT,
            emailed_offline        INTEGER NOT NULL DEFAULT 0,
            created_at_us          INTEGER NOT NULL,
            updated_at_us          INTEGER NOT NULL,
            expires_at_us          INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_join_req_owner
            ON session_join_requests(owner_user_id, status, updated_at_us DESC);
        CREATE INDEX IF NOT EXISTS idx_join_req_requester
            ON session_join_requests(requester_user_id, status, updated_at_us DESC);
        CREATE INDEX IF NOT EXISTS idx_join_req_session
            ON session_join_requests(session_id, requester_user_id);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_join_req_unique_pending
            ON session_join_requests(session_id, requester_user_id)
            WHERE status = 'PENDING';
        CREATE TABLE IF NOT EXISTS email_outbox (
            outbox_id     TEXT PRIMARY KEY NOT NULL,
            to_email      TEXT NOT NULL,
            subject       TEXT NOT NULL,
            body_text     TEXT NOT NULL,
            request_id    TEXT NOT NULL,
            status        TEXT NOT NULL,
            created_at_us INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS password_reset_tokens (
            token_hash    TEXT PRIMARY KEY NOT NULL,
            user_id       TEXT NOT NULL,
            created_at_us INTEGER NOT NULL,
            expires_at_us INTEGER NOT NULL,
            used_at_us    INTEGER
        );
        CREATE INDEX IF NOT EXISTS idx_password_reset_tokens_user
            ON password_reset_tokens(user_id, created_at_us DESC);
        CREATE TABLE IF NOT EXISTS recovery_email_attempts (
            attempt_id    TEXT PRIMARY KEY NOT NULL,
            email_sha256  TEXT NOT NULL,
            user_id       TEXT NOT NULL,
            created_at_us INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_recovery_email_attempts_lookup
            ON recovery_email_attempts(email_sha256, created_at_us DESC);
        CREATE TABLE IF NOT EXISTS session_participants (
            session_id    TEXT NOT NULL,
            user_id       TEXT NOT NULL,
            username      TEXT NOT NULL,
            display_name  TEXT NOT NULL,
            role          TEXT NOT NULL,
            character_id  TEXT,
            updated_at_us INTEGER NOT NULL,
            PRIMARY KEY (session_id, user_id)
        );
        CREATE TABLE IF NOT EXISTS session_characters (
            session_id    TEXT NOT NULL,
            user_id       TEXT NOT NULL,
            character_id  TEXT NOT NULL,
            updated_at_us INTEGER NOT NULL,
            PRIMARY KEY (session_id, user_id)
        );
        CREATE TABLE IF NOT EXISTS session_event_history (
            session_id     TEXT NOT NULL,
            sequence_num   INTEGER NOT NULL,
            event_kind     TEXT NOT NULL,
            timestamp_us   INTEGER NOT NULL,
            sender_user_id TEXT NOT NULL,
            visibility     TEXT NOT NULL,
            payload_json   TEXT NOT NULL,
            PRIMARY KEY (session_id, sequence_num)
        );
        CREATE INDEX IF NOT EXISTS idx_session_event_history_sid
            ON session_event_history(session_id, sequence_num);
        CREATE TABLE IF NOT EXISTS session_world_ledger (
            session_id    TEXT PRIMARY KEY,
            ledger_json   TEXT NOT NULL,
            updated_at_us INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS session_ai_players (
            session_id       TEXT NOT NULL,
            user_id          TEXT NOT NULL,
            display_name     TEXT NOT NULL,
            character_id     TEXT,
            persona_prompt   TEXT NOT NULL,
            provider         TEXT NOT NULL,
            model_id         TEXT NOT NULL,
            service_url      TEXT,
            auto_respond     INTEGER NOT NULL DEFAULT 1,
            max_rally_turns  INTEGER NOT NULL DEFAULT 2,
            updated_at_us    INTEGER NOT NULL,
            PRIMARY KEY (session_id, user_id)
        );
        CREATE TABLE IF NOT EXISTS saved_maps (
            map_id        TEXT PRIMARY KEY NOT NULL,
            owner_user_id TEXT NOT NULL,
            title         TEXT NOT NULL,
            theme_preset  TEXT,
            grid_width    INTEGER NOT NULL,
            grid_height   INTEGER NOT NULL,
            cell_size_cm  INTEGER NOT NULL DEFAULT 100,
            floor_count   INTEGER NOT NULL DEFAULT 1,
            prop_count    INTEGER NOT NULL DEFAULT 0,
            wall_count    INTEGER NOT NULL DEFAULT 0,
            surface_count INTEGER NOT NULL DEFAULT 0,
            map_json      TEXT NOT NULL,
            created_at_us INTEGER NOT NULL,
            updated_at_us INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_saved_maps_owner ON saved_maps(owner_user_id, updated_at_us DESC);
        CREATE TABLE IF NOT EXISTS session_npcs (
            character_id          TEXT NOT NULL,
            session_id            TEXT NOT NULL,
            campaign_tag          TEXT NOT NULL,
            owner_user_id         TEXT NOT NULL,
            character_name        TEXT NOT NULL,
            callsign_or_role      TEXT NOT NULL,
            age_years             INTEGER NOT NULL,
            public_summary        TEXT NOT NULL,
            apparent_condition    TEXT NOT NULL,
            gm_secret_dossier     TEXT NOT NULL,
            psyche_json           TEXT NOT NULL,
            top_skills_json       TEXT NOT NULL,
            sheet_json            TEXT NOT NULL,
            is_persistent         INTEGER NOT NULL DEFAULT 1,
            updated_at_us         INTEGER NOT NULL,
            disposition           TEXT,
            faction_id            TEXT,
            immediate_agenda      TEXT,
            core_drive            TEXT,
            dual_psyche_wedge_hint TEXT,
            PRIMARY KEY (session_id, character_id)
        );
        CREATE INDEX IF NOT EXISTS idx_session_npcs_sid ON session_npcs(session_id, updated_at_us DESC);
        CREATE INDEX IF NOT EXISTS idx_session_npcs_owner_ctag ON session_npcs(owner_user_id, campaign_tag);
        CREATE TABLE IF NOT EXISTS subscriptions (
            user_id                  TEXT PRIMARY KEY NOT NULL,
            provider                 TEXT NOT NULL,
            external_customer_id     TEXT,
            external_subscription_id TEXT,
            plan_tier                TEXT NOT NULL DEFAULT 'FREE',
            status                   TEXT NOT NULL DEFAULT 'NONE',
            current_period_end_us    INTEGER,
            updated_at_us            INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_subscriptions_ext_sub
            ON subscriptions(provider, external_subscription_id);
        CREATE TABLE IF NOT EXISTS billing_webhook_events (
            event_id        TEXT PRIMARY KEY NOT NULL,
            provider        TEXT NOT NULL,
            event_type      TEXT NOT NULL,
            processed_at_us INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS module_entitlements (
            user_id        TEXT NOT NULL,
            pack_id        TEXT NOT NULL,
            license_source TEXT NOT NULL,
            granted_at_us  INTEGER NOT NULL,
            expires_at_us  INTEGER,
            PRIMARY KEY (user_id, pack_id)
        );
        CREATE TABLE IF NOT EXISTS monthly_usage_ledger (
            user_id                  TEXT NOT NULL,
            year_month               TEXT NOT NULL,
            turn_relay_bytes         INTEGER NOT NULL DEFAULT 0,
            managed_ai_cost_microusd INTEGER NOT NULL DEFAULT 0,
            asset_storage_bytes      INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (user_id, year_month)
        );
        "#,
    )
    .execute(db_pool)
    .await?;

    // Idempotent column migrations for pre-existing SQLite databases.
    for alter_sql in [
        "ALTER TABLE users ADD COLUMN email TEXT",
        "ALTER TABLE users ADD COLUMN plan_tier TEXT NOT NULL DEFAULT 'FREE'",
        "ALTER TABLE auth_tokens ADD COLUMN expires_at_us INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE saved_sessions ADD COLUMN owner_user_id TEXT",
        "ALTER TABLE saved_sessions ADD COLUMN campaign_id TEXT",
        "ALTER TABLE saved_sessions ADD COLUMN title TEXT",
        "ALTER TABLE saved_sessions ADD COLUMN is_discoverable INTEGER NOT NULL DEFAULT 1",
        "ALTER TABLE saved_sessions ADD COLUMN allow_join_requests INTEGER NOT NULL DEFAULT 1",
        "ALTER TABLE session_join_requests ADD COLUMN request_kind TEXT NOT NULL DEFAULT 'JOIN_SESSION'",
        "ALTER TABLE session_join_requests ADD COLUMN proposed_session_title TEXT",
        "ALTER TABLE session_join_requests ADD COLUMN proposed_session_mode TEXT",
        "ALTER TABLE session_join_requests ADD COLUMN proposed_enable_ai_gm INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE session_npcs ADD COLUMN disposition TEXT",
        "ALTER TABLE session_npcs ADD COLUMN faction_id TEXT",
        "ALTER TABLE session_npcs ADD COLUMN immediate_agenda TEXT",
        "ALTER TABLE session_npcs ADD COLUMN core_drive TEXT",
        "ALTER TABLE session_npcs ADD COLUMN dual_psyche_wedge_hint TEXT",
    ] {
        let _ = sqlx::query(alter_sql).execute(db_pool).await;
    }

    sqlx::query(
        r#"
        CREATE UNIQUE INDEX IF NOT EXISTS idx_users_email_nocase
            ON users(email COLLATE NOCASE) WHERE email IS NOT NULL AND email != '';
        UPDATE saved_sessions
            SET owner_user_id = host_user_id
            WHERE owner_user_id IS NULL OR owner_user_id = '';
        CREATE INDEX IF NOT EXISTS idx_saved_sessions_owner
            ON saved_sessions(owner_user_id, campaign_id, updated_at_us DESC);
        "#,
    )
    .execute(db_pool)
    .await?;

    // Migrate legacy single-column PK session_npcs(character_id) -> composite PK(session_id, character_id)
    // so starter NPCs in separate sessions never overwrite each other.
    let npc_pk_cols: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pragma_table_info('session_npcs') WHERE pk > 0",
    )
    .fetch_one(db_pool)
    .await
    .unwrap_or(2);
    if npc_pk_cols == 1 {
        let mut tx = db_pool.begin().await?;
        sqlx::query(
            r#"
            CREATE TABLE session_npcs_v2 (
                character_id           TEXT NOT NULL,
                session_id             TEXT NOT NULL,
                campaign_tag           TEXT NOT NULL,
                owner_user_id          TEXT NOT NULL,
                character_name         TEXT NOT NULL,
                callsign_or_role       TEXT NOT NULL,
                age_years              INTEGER NOT NULL,
                public_summary         TEXT NOT NULL,
                apparent_condition     TEXT NOT NULL,
                gm_secret_dossier      TEXT NOT NULL,
                psyche_json            TEXT NOT NULL,
                top_skills_json        TEXT NOT NULL,
                sheet_json             TEXT NOT NULL,
                is_persistent          INTEGER NOT NULL DEFAULT 1,
                updated_at_us          INTEGER NOT NULL,
                disposition            TEXT,
                faction_id             TEXT,
                immediate_agenda       TEXT,
                core_drive             TEXT,
                dual_psyche_wedge_hint TEXT,
                PRIMARY KEY (session_id, character_id)
            );
            INSERT INTO session_npcs_v2
            SELECT character_id, session_id, campaign_tag, owner_user_id,
                   character_name, callsign_or_role, age_years, public_summary,
                   apparent_condition, gm_secret_dossier, psyche_json, top_skills_json,
                   sheet_json, is_persistent, updated_at_us,
                   disposition, faction_id, immediate_agenda, core_drive, dual_psyche_wedge_hint
            FROM session_npcs;
            DROP TABLE session_npcs;
            ALTER TABLE session_npcs_v2 RENAME TO session_npcs;
            CREATE INDEX IF NOT EXISTS idx_session_npcs_sid ON session_npcs(session_id, updated_at_us DESC);
            CREATE INDEX IF NOT EXISTS idx_session_npcs_owner_ctag ON session_npcs(owner_user_id, campaign_tag);
            "#,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }

    Ok(())
}
