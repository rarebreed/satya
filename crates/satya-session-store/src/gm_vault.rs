//! Persistent SQLite GM Vault (`gm_documents`, `gm_memories`, `session_combat_state`)
//! unified via [`GmVaultRecord`], plus combat tracker persistence and role-filtered views.

use std::collections::{BTreeSet, HashSet};

use chrono::Utc;
use satya_maps::sync_combatants_onto_tactical_map;
use satya_schema::{
    CharacterSheetRecord, CombatStance, CombatTrackerState, CombatantTickEntry, GmDocumentRecord,
    GmDocumentSource, GmMapUpdateRequest, GmMemoryCategory, GmMemoryNoteRecord, MessageVisibility,
    Participant, ParticipantKind, UpdateCombatTrackerRequest, UpsertGmMemoryRequest,
    is_campaign_default_id,
};
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use crate::auth::{AuthAndSessionManager, ProtectedSession};
use crate::db::{DbEnum, SqliteRowExt};
use crate::validation::sanitize_and_guard_gm_document;

/// Extracts a normalized NPC name from an auto-generated `NPC: <Name> (<Role>)` memory title.
#[must_use]
pub fn extract_npc_name_from_memory_title(title: &str) -> Option<String> {
    let rest = title.trim().strip_prefix("NPC:")?;
    let name_part = rest.split('(').next().unwrap_or(rest).trim();
    if name_part.is_empty() {
        None
    } else {
        Some(name_part.to_ascii_lowercase())
    }
}

/// Canonicalizes `mem-scenario-director` to its per-session key so multi-session SQLite
/// deployments never overwrite another table's Scenario Director note.
#[must_use]
pub fn canonicalize_gm_memory_id(session_id: &str, raw_memory_id: &str) -> String {
    let trimmed = raw_memory_id.trim();
    if trimmed == "mem-scenario-director" {
        format!("mem-scenario-director-{session_id}")
    } else {
        trimmed.to_string()
    }
}

/// Shared persistence contract unifying [`GmDocumentRecord`] (`gm_documents`) and
/// [`GmMemoryNoteRecord`] (`gm_memories`) SQLite upserts, ownership-scoped loads, and deletes.
pub trait GmVaultRecord: Sized {
    /// Returns the record's unique ID (`doc_id` or `memory_id`).
    fn record_id(&self) -> &str;
    /// Returns the owning `session_id`.
    fn session_id(&self) -> &str;
    /// Returns the owning user ID (`uploader_user_id` or `author_user_id`).
    fn owner_user_id(&self) -> &str;
    /// Decodes a row from the backing SQLite table.
    fn from_sqlite_row(row: &sqlx::sqlite::SqliteRow) -> Option<Self>;
    /// Persists or updates `self` in SQLite.
    fn upsert_in_pool<'a>(
        &'a self,
        pool: &'a SqlitePool,
    ) -> impl std::future::Future<Output = anyhow::Result<()>> + Send + 'a;
    /// Deletes a record by ID from SQLite.
    fn delete_from_pool<'a>(
        pool: &'a SqlitePool,
        record_id: &'a str,
    ) -> impl std::future::Future<Output = anyhow::Result<()>> + Send + 'a;
}

impl GmVaultRecord for GmDocumentRecord {
    fn record_id(&self) -> &str {
        &self.doc_id
    }

    fn session_id(&self) -> &str {
        &self.session_id
    }

    fn owner_user_id(&self) -> &str {
        &self.uploader_user_id
    }

    fn from_sqlite_row(r: &sqlx::sqlite::SqliteRow) -> Option<Self> {
        let char_cnt: i64 = r.try_get("char_count").unwrap_or(0);
        let ctag: String = r.try_get("campaign_tag").ok()?;
        Some(GmDocumentRecord {
            doc_id: r.try_get("doc_id").ok()?,
            session_id: r.try_get("session_id").ok()?,
            uploader_user_id: r.try_get("uploader_user_id").ok()?,
            uploader_display_name: r.try_get("uploader_display_name").ok()?,
            title: r.try_get("title").ok()?,
            source_kind: r
                .get_enum::<GmDocumentSource>("source_kind")
                .unwrap_or(GmDocumentSource::DirectTextUpload),
            google_file_id: r.try_get("google_file_id").ok().flatten(),
            visibility: MessageVisibility::GmOnly,
            sanitized_content: r.try_get("sanitized_content").ok()?,
            char_count: char_cnt.max(0) as usize,
            safety_flagged: r.get_bool("safety_flagged", false),
            is_persistent: true,
            campaign_tag: Some(ctag),
            created_at_us: r.try_get("created_at_us").unwrap_or(0),
        })
    }

    async fn upsert_in_pool(&self, pool: &SqlitePool) -> anyhow::Result<()> {
        let tag = self
            .campaign_tag
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.session_id);
        sqlx::query(
            r#"
            INSERT INTO gm_documents (
                doc_id, session_id, campaign_tag, uploader_user_id, uploader_display_name,
                title, source_kind, google_file_id, sanitized_content, char_count,
                safety_flagged, created_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(doc_id) DO UPDATE SET
                campaign_tag = excluded.campaign_tag,
                title = excluded.title,
                sanitized_content = excluded.sanitized_content,
                char_count = excluded.char_count
            "#,
        )
        .bind(&self.doc_id)
        .bind(&self.session_id)
        .bind(tag)
        .bind(&self.uploader_user_id)
        .bind(&self.uploader_display_name)
        .bind(&self.title)
        .bind(DbEnum(self.source_kind))
        .bind(&self.google_file_id)
        .bind(&self.sanitized_content)
        .bind(self.char_count as i64)
        .bind(i64::from(self.safety_flagged))
        .bind(self.created_at_us)
        .execute(pool)
        .await?;
        Ok(())
    }

    async fn delete_from_pool(pool: &SqlitePool, record_id: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM gm_documents WHERE doc_id = ?1")
            .bind(record_id)
            .execute(pool)
            .await?;
        Ok(())
    }
}

impl GmVaultRecord for GmMemoryNoteRecord {
    fn record_id(&self) -> &str {
        &self.memory_id
    }

    fn session_id(&self) -> &str {
        &self.session_id
    }

    fn owner_user_id(&self) -> &str {
        &self.author_user_id
    }

    fn from_sqlite_row(r: &sqlx::sqlite::SqliteRow) -> Option<Self> {
        let cat_raw: String = r.try_get("category").ok()?;
        Some(GmMemoryNoteRecord {
            memory_id: r.try_get("memory_id").ok()?,
            session_id: r.try_get("session_id").ok()?,
            campaign_tag: r.try_get("campaign_tag").ok()?,
            author_user_id: r.try_get("author_user_id").ok()?,
            author_display_name: r.try_get("author_display_name").ok()?,
            category: GmMemoryCategory::parse_loose(&cat_raw),
            title: r.try_get("title").ok()?,
            content: r.try_get("content").ok()?,
            is_pinned: r.get_bool("is_pinned", false),
            is_persistent: r.get_bool("is_persistent", true),
            updated_at_us: r.try_get("updated_at_us").unwrap_or(0),
        })
    }

    async fn upsert_in_pool(&self, pool: &SqlitePool) -> anyhow::Result<()> {
        sqlx::query(
            r#"
            INSERT INTO gm_memories (
                memory_id, session_id, campaign_tag, author_user_id, author_display_name,
                category, title, content, is_pinned, is_persistent, updated_at_us
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(memory_id) DO UPDATE SET
                campaign_tag = excluded.campaign_tag,
                category = excluded.category,
                title = excluded.title,
                content = excluded.content,
                is_pinned = excluded.is_pinned,
                is_persistent = excluded.is_persistent,
                updated_at_us = excluded.updated_at_us
            "#,
        )
        .bind(&self.memory_id)
        .bind(&self.session_id)
        .bind(&self.campaign_tag)
        .bind(&self.author_user_id)
        .bind(&self.author_display_name)
        .bind(self.category.as_str())
        .bind(&self.title)
        .bind(&self.content)
        .bind(i64::from(self.is_pinned))
        .bind(i64::from(self.is_persistent))
        .bind(self.updated_at_us)
        .execute(pool)
        .await?;
        Ok(())
    }

    async fn delete_from_pool(pool: &SqlitePool, record_id: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM gm_memories WHERE memory_id = ?1")
            .bind(record_id)
            .execute(pool)
            .await?;
        Ok(())
    }
}

impl AuthAndSessionManager {
    pub(crate) fn push_memory_dedup_npc(
        target: &mut Vec<GmMemoryNoteRecord>,
        mem: GmMemoryNoteRecord,
    ) {
        let dup_npc = mem.memory_id.starts_with("mem_npc_")
            && extract_npc_name_from_memory_title(&mem.title).is_some_and(|n| {
                target.iter().any(|existing| {
                    existing.memory_id.starts_with("mem_npc_")
                        && extract_npc_name_from_memory_title(&existing.title).as_deref()
                            == Some(n.as_str())
                })
            });
        if !dup_npc && !target.iter().any(|m| m.memory_id == mem.memory_id) {
            target.push(mem);
        }
    }

    /// Resolves `(session_ctag, host_uid)` for `sid`, checking caller GM authorization.
    fn check_gm_caller(
        session: &ProtectedSession,
        sid: &str,
        caller_user_id: Option<&str>,
        is_gm_service: bool,
        err_msg: &str,
    ) -> anyhow::Result<(String, String)> {
        if !is_gm_service {
            let uid = caller_user_id.unwrap_or("");
            let caller = session
                .roster
                .get(uid)
                .ok_or_else(|| anyhow::anyhow!("Caller is not in session '{sid}'"))?;
            if !caller.role.is_human_gm_or_co_gm() {
                anyhow::bail!("{err_msg}");
            }
        }
        Ok((session.campaign_tag.clone(), session.host_user_id.clone()))
    }

    /// Persists or updates a [`GmDocumentRecord`] in SQLite `gm_documents`.
    pub async fn persist_gm_doc_to_db(&self, doc: &GmDocumentRecord) -> anyhow::Result<()> {
        doc.upsert_in_pool(self.db_pool()).await
    }

    /// Removes a [`GmDocumentRecord`] from SQLite `gm_documents`.
    pub async fn delete_gm_doc_from_db(&self, doc_id: &str) -> anyhow::Result<()> {
        GmDocumentRecord::delete_from_pool(self.db_pool(), doc_id).await
    }

    /// Loads persistent [`GmDocumentRecord`]s matching `session_or_campaign_tag` from SQLite.
    pub async fn load_persistent_gm_docs_from_db(
        &self,
        session_or_campaign_tag: &str,
        owner_user_id: Option<&str>,
    ) -> Vec<GmDocumentRecord> {
        let key = session_or_campaign_tag.trim();
        let rows = if let Some(uid) = owner_user_id {
            sqlx::query(
                r#"
                SELECT doc_id, session_id, campaign_tag, uploader_user_id, uploader_display_name,
                       title, source_kind, google_file_id, sanitized_content, char_count,
                       safety_flagged, created_at_us
                FROM gm_documents
                WHERE (session_id = ?1 OR campaign_tag = ?1 COLLATE NOCASE)
                  AND (uploader_user_id = ?2 OR EXISTS(
                      SELECT 1 FROM saved_sessions s
                      WHERE s.session_id = gm_documents.session_id AND s.host_user_id = ?2
                  ))
                ORDER BY created_at_us ASC
                "#,
            )
            .bind(key)
            .bind(uid)
            .fetch_all(self.db_pool())
            .await
        } else {
            sqlx::query(
                r#"
                SELECT doc_id, session_id, campaign_tag, uploader_user_id, uploader_display_name,
                       title, source_kind, google_file_id, sanitized_content, char_count,
                       safety_flagged, created_at_us
                FROM gm_documents
                WHERE session_id = ?1 OR campaign_tag = ?1 COLLATE NOCASE
                ORDER BY created_at_us ASC
                "#,
            )
            .bind(key)
            .fetch_all(self.db_pool())
            .await
        };
        rows.map(|list| {
            list.iter()
                .filter_map(GmDocumentRecord::from_sqlite_row)
                .collect()
        })
        .unwrap_or_default()
    }

    /// Toggles `is_persistent` (and optional `campaign_tag`) on an existing `GM_ONLY` document.
    pub async fn toggle_session_gm_document_persistence(
        &self,
        session_id: &str,
        caller_user_id: &str,
        doc_id: &str,
        is_persistent: bool,
        campaign_tag: Option<String>,
    ) -> anyhow::Result<(GmDocumentRecord, Vec<String>)> {
        let sid = session_id.trim();
        let (updated_doc, delivery_ids) = {
            let mut guard = self.sessions.write().await;
            let session = guard
                .get_mut(sid)
                .ok_or_else(|| anyhow::anyhow!("Session '{sid}' does not exist"))?;
            let caller =
                session.roster.get(caller_user_id).cloned().ok_or_else(|| {
                    anyhow::anyhow!("Caller is not an active participant in '{sid}'")
                })?;
            let is_gm = caller.role.is_human_gm_or_co_gm();

            if let Some(tag_override) = campaign_tag
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                && is_gm
            {
                session.campaign_tag = tag_override.to_string();
            }
            let session_ctag = session.campaign_tag.clone();

            let doc = session
                .gm_documents
                .iter_mut()
                .find(|d| d.doc_id == doc_id.trim())
                .ok_or_else(|| anyhow::anyhow!("Document '{doc_id}' not found in '{sid}'"))?;

            if !is_gm && doc.uploader_user_id != caller_user_id {
                anyhow::bail!("Only the session GM or document uploader can change persistence");
            }

            doc.is_persistent = is_persistent;
            if let Some(tag) = campaign_tag
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
            {
                doc.campaign_tag = Some(tag);
            } else if doc.campaign_tag.is_none() {
                doc.campaign_tag = Some(session_ctag);
            }
            let updated = doc.clone();

            let mut recipients: Vec<String> = session
                .roster
                .values()
                .filter(|p| {
                    p.participant_kind == ParticipantKind::Human
                        && (p.role.is_human_gm_or_co_gm() || p.user_id == updated.uploader_user_id)
                })
                .map(|p| p.user_id.clone())
                .collect();
            recipients.sort();
            recipients.dedup();
            (updated, recipients)
        };

        if updated_doc.is_persistent {
            updated_doc.upsert_in_pool(self.db_pool()).await?;
        } else {
            GmDocumentRecord::delete_from_pool(self.db_pool(), &updated_doc.doc_id).await?;
        }

        Ok((updated_doc, delivery_ids))
    }

    /// Deletes a `GM_ONLY` document from in-memory session state and SQLite `gm_documents`.
    pub async fn delete_session_gm_document(
        &self,
        session_id: &str,
        caller_user_id: &str,
        doc_id: &str,
    ) -> anyhow::Result<bool> {
        let sid = session_id.trim();
        let did = doc_id.trim();
        if is_campaign_default_id(did) {
            anyhow::bail!("Built-in campaign default documents cannot be deleted");
        }
        let (removed_in_mem, is_gm, session_ctag, host_uid) = {
            let mut guard = self.sessions.write().await;
            let session = guard
                .get_mut(sid)
                .ok_or_else(|| anyhow::anyhow!("Session '{sid}' does not exist"))?;
            let caller = session
                .roster
                .get(caller_user_id)
                .ok_or_else(|| anyhow::anyhow!("Caller is not an active participant in '{sid}'"))?;
            let is_gm = caller.role.is_human_gm_or_co_gm();
            let ctag = session.campaign_tag.clone();
            let huid = session.host_user_id.clone();

            if let Some(idx) = session.gm_documents.iter().position(|d| d.doc_id == did) {
                if !is_gm && session.gm_documents[idx].uploader_user_id != caller_user_id {
                    anyhow::bail!(
                        "Only the session GM or document uploader can delete this document"
                    );
                }
                session.gm_documents.remove(idx);
                (true, is_gm, ctag, huid)
            } else {
                (false, is_gm, ctag, huid)
            }
        };

        if !removed_in_mem {
            let row = sqlx::query(
                "SELECT uploader_user_id, session_id, campaign_tag FROM gm_documents WHERE doc_id = ?1",
            )
            .bind(did)
            .fetch_optional(self.db_pool())
            .await?;
            let Some(row) = row else {
                return Ok(false);
            };
            let row_sid: String = row.try_get("session_id").unwrap_or_default();
            let row_ctag: String = row.try_get("campaign_tag").unwrap_or_default();
            let uploader_uid: String = row.try_get("uploader_user_id").unwrap_or_default();
            let owned_campaign = !session_ctag.is_empty()
                && row_ctag.eq_ignore_ascii_case(&session_ctag)
                && uploader_uid == host_uid;
            if row_sid != sid && !owned_campaign {
                anyhow::bail!("Document '{did}' does not belong to session '{sid}'");
            }
            if !is_gm && uploader_uid != caller_user_id {
                anyhow::bail!("Only the session GM or document uploader can delete this document");
            }
        }

        let res = sqlx::query(
            r#"
            DELETE FROM gm_documents
            WHERE doc_id = ?1
              AND (session_id = ?2 OR (campaign_tag = ?3 COLLATE NOCASE AND uploader_user_id = ?4))
            "#,
        )
        .bind(did)
        .bind(sid)
        .bind(&session_ctag)
        .bind(&host_uid)
        .execute(self.db_pool())
        .await?;
        Ok(removed_in_mem || res.rows_affected() > 0)
    }

    /// Loads persistent [`GmMemoryNoteRecord`]s matching `session_or_campaign_tag` from SQLite.
    pub async fn load_persistent_gm_memories_from_db(
        &self,
        session_or_campaign_tag: &str,
        owner_user_id: Option<&str>,
    ) -> Vec<GmMemoryNoteRecord> {
        let key = session_or_campaign_tag.trim();
        let query_res = if let Some(uid) = owner_user_id {
            sqlx::query(
                r#"
                SELECT memory_id, session_id, campaign_tag, author_user_id, author_display_name,
                       category, title, content, is_pinned, is_persistent, updated_at_us
                FROM gm_memories
                WHERE (session_id = ?1 OR campaign_tag = ?1 COLLATE NOCASE)
                  AND (author_user_id = ?2 OR EXISTS(
                      SELECT 1 FROM saved_sessions s
                      WHERE s.session_id = gm_memories.session_id AND s.host_user_id = ?2
                  ))
                ORDER BY is_pinned DESC, updated_at_us DESC
                "#,
            )
            .bind(key)
            .bind(uid)
            .fetch_all(self.db_pool())
            .await
        } else {
            sqlx::query(
                r#"
                SELECT memory_id, session_id, campaign_tag, author_user_id, author_display_name,
                       category, title, content, is_pinned, is_persistent, updated_at_us
                FROM gm_memories
                WHERE session_id = ?1 OR campaign_tag = ?1 COLLATE NOCASE
                ORDER BY is_pinned DESC, updated_at_us DESC
                "#,
            )
            .bind(key)
            .fetch_all(self.db_pool())
            .await
        };
        let Ok(rows) = query_res else {
            return Vec::new();
        };

        let mut seen_npc_names: HashSet<String> = HashSet::new();
        rows.iter()
            .filter_map(|r| {
                let rec = GmMemoryNoteRecord::from_sqlite_row(r)?;
                if rec.memory_id.starts_with("mem_npc_")
                    && let Some(npc_name) = extract_npc_name_from_memory_title(&rec.title)
                    && !seen_npc_names.insert(npc_name)
                {
                    return None;
                }
                Some(rec)
            })
            .collect()
    }

    /// Creates or updates a [`GmMemoryNoteRecord`] in `session_id`.
    pub async fn upsert_session_gm_memory(
        &self,
        session_id: &str,
        author_user_id: &str,
        author_display_name: &str,
        is_gm_service: bool,
        req: UpsertGmMemoryRequest,
    ) -> anyhow::Result<GmMemoryNoteRecord> {
        let (clean_title, clean_content, _) =
            sanitize_and_guard_gm_document(&req.title, &req.content)
                .map_err(|e| anyhow::anyhow!(e))?;

        let sid = session_id.trim();
        let now_us = Utc::now().timestamp_micros();
        let mem_id = req
            .memory_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|id| canonicalize_gm_memory_id(sid, id))
            .unwrap_or_else(|| format!("mem_{}", Uuid::now_v7()));

        if let Some(existing_row) =
            sqlx::query("SELECT session_id, author_user_id FROM gm_memories WHERE memory_id = ?1")
                .bind(&mem_id)
                .fetch_optional(self.db_pool())
                .await
                .ok()
                .flatten()
        {
            let existing_sid: String = existing_row.try_get("session_id").unwrap_or_default();
            let existing_author: String =
                existing_row.try_get("author_user_id").unwrap_or_default();
            if existing_sid != sid && existing_author != author_user_id {
                anyhow::bail!("memory_id '{mem_id}' belongs to another session");
            }
        }

        let record = {
            let mut guard = self.sessions.write().await;
            if let Some(session) = guard.get_mut(sid) {
                if !is_gm_service {
                    let caller = session.roster.get(author_user_id).ok_or_else(|| {
                        anyhow::anyhow!("Caller is not an active participant in '{sid}'")
                    })?;
                    if !caller.role.is_human_gm_or_co_gm() {
                        anyhow::bail!("Only the session Game Master can edit GM memory notes");
                    }
                }
                if let Some(ctag) = req
                    .campaign_tag
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    session.campaign_tag = ctag.to_string();
                }
                let rec = GmMemoryNoteRecord {
                    memory_id: mem_id.clone(),
                    session_id: sid.to_string(),
                    campaign_tag: session.campaign_tag.clone(),
                    author_user_id: author_user_id.to_string(),
                    author_display_name: author_display_name.to_string(),
                    category: req.category,
                    title: clean_title,
                    content: clean_content,
                    is_pinned: req.is_pinned,
                    is_persistent: req.is_persistent,
                    updated_at_us: now_us,
                };
                if let Some(existing) = session.gm_memories.iter_mut().find(|m| {
                    m.memory_id == rec.memory_id || m.title.eq_ignore_ascii_case(&rec.title)
                }) {
                    *existing = rec.clone();
                } else {
                    session.gm_memories.push(rec.clone());
                }
                if rec.memory_id.starts_with("mem_npc_")
                    && let Some(npc_name) = extract_npc_name_from_memory_title(&rec.title)
                {
                    session.gm_memories.retain(|m| {
                        m.memory_id == rec.memory_id
                            || !m.memory_id.starts_with("mem_npc_")
                            || extract_npc_name_from_memory_title(&m.title).as_deref()
                                != Some(npc_name.as_str())
                    });
                }
                rec
            } else if is_gm_service {
                let ctag = req
                    .campaign_tag
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| sid.to_string());
                GmMemoryNoteRecord {
                    memory_id: mem_id,
                    session_id: sid.to_string(),
                    campaign_tag: ctag,
                    author_user_id: author_user_id.to_string(),
                    author_display_name: author_display_name.to_string(),
                    category: req.category,
                    title: clean_title,
                    content: clean_content,
                    is_pinned: req.is_pinned,
                    is_persistent: req.is_persistent,
                    updated_at_us: now_us,
                }
            } else {
                anyhow::bail!("Session '{sid}' does not exist");
            }
        };

        if record.is_persistent {
            record.upsert_in_pool(self.db_pool()).await?;
        } else {
            let _ = sqlx::query("DELETE FROM gm_memories WHERE memory_id = ?1 AND session_id = ?2")
                .bind(&record.memory_id)
                .bind(&record.session_id)
                .execute(self.db_pool())
                .await;
        }

        Ok(record)
    }

    pub(crate) async fn persist_gm_memory_to_db(
        &self,
        record: &GmMemoryNoteRecord,
    ) -> anyhow::Result<()> {
        record.upsert_in_pool(self.db_pool()).await
    }

    async fn delete_duplicate_npc_memories_from_db(
        &self,
        session_id: &str,
        campaign_tag: &str,
        npc_name: &str,
        keep_memory_id: Option<&str>,
    ) {
        let Ok(rows) = sqlx::query(
            r#"
            SELECT memory_id, title FROM gm_memories
            WHERE memory_id LIKE 'mem_npc_%'
              AND (session_id = ?1 OR campaign_tag = ?1 COLLATE NOCASE OR campaign_tag = ?2 COLLATE NOCASE)
            "#,
        )
        .bind(session_id)
        .bind(campaign_tag)
        .fetch_all(self.db_pool())
        .await
        else {
            return;
        };

        for row in rows {
            let Ok(mid) = row.try_get::<String, _>("memory_id") else {
                continue;
            };
            if keep_memory_id == Some(mid.as_str()) {
                continue;
            }
            let Ok(title) = row.try_get::<String, _>("title") else {
                continue;
            };
            if extract_npc_name_from_memory_title(&title).as_deref() == Some(npc_name) {
                let _ = GmMemoryNoteRecord::delete_from_pool(self.db_pool(), &mid).await;
            }
        }
    }

    async fn sync_npc_persistence_from_memory(
        &self,
        memory_id: &str,
        title: &str,
        session_id: &str,
        campaign_tag: &str,
        is_persistent: bool,
    ) {
        if let Some(npc_id) = memory_id.strip_prefix("mem_") {
            let _ = sqlx::query(
                "UPDATE session_npcs SET is_persistent = ?1 WHERE character_id = ?2 AND (session_id = ?3 OR campaign_tag = ?3 COLLATE NOCASE OR campaign_tag = ?4 COLLATE NOCASE)",
            )
            .bind(i32::from(is_persistent))
            .bind(npc_id)
            .bind(session_id)
            .bind(campaign_tag)
            .execute(self.db_pool())
            .await;
            if memory_id.starts_with("mem_npc_")
                && let Some(npc_name) = extract_npc_name_from_memory_title(title)
            {
                let _ = sqlx::query(
                    "UPDATE session_npcs SET is_persistent = ?1 WHERE LOWER(TRIM(character_name)) = ?2 AND (session_id = ?3 OR campaign_tag = ?3 COLLATE NOCASE OR campaign_tag = ?4 COLLATE NOCASE)",
                )
                .bind(i32::from(is_persistent))
                .bind(&npc_name)
                .bind(session_id)
                .bind(campaign_tag)
                .execute(self.db_pool())
                .await;
            }
        }
    }

    /// Toggles `is_persistent` on a GM memory note in `session_id`, syncing SQLite `gm_memories`
    /// and any companion `session_npcs` entry when `memory_id` is `mem_<character_id>`.
    pub async fn toggle_session_gm_memory_persistence(
        &self,
        session_id: &str,
        caller_user_id: Option<&str>,
        is_gm_service: bool,
        memory_id: &str,
        is_persistent: bool,
        campaign_tag: Option<String>,
    ) -> anyhow::Result<GmMemoryNoteRecord> {
        let sid = session_id.trim();
        let mid = canonicalize_gm_memory_id(sid, memory_id);
        let now_us = Utc::now().timestamp_micros();
        if !self.sessions.read().await.contains_key(sid) {
            let _ = self.rehydrate_session_from_db(sid).await;
        }

        let (session_ctag, host_uid) = {
            let guard = self.sessions.read().await;
            if let Some(session) = guard.get(sid) {
                (session.campaign_tag.clone(), session.host_user_id.clone())
            } else if is_gm_service {
                (sid.to_string(), String::new())
            } else {
                anyhow::bail!("Session '{sid}' does not exist");
            }
        };

        let db_fallback = sqlx::query(
            r#"
            SELECT memory_id, session_id, campaign_tag, author_user_id, author_display_name,
                   category, title, content, is_pinned, is_persistent, updated_at_us
            FROM gm_memories
            WHERE memory_id = ?1
              AND (session_id = ?2
                   OR (campaign_tag = ?3 COLLATE NOCASE AND (?4 = '' OR author_user_id = ?4)))
            "#,
        )
        .bind(&mid)
        .bind(sid)
        .bind(&session_ctag)
        .bind(&host_uid)
        .fetch_optional(self.db_pool())
        .await
        .ok()
        .flatten()
        .and_then(|r| GmMemoryNoteRecord::from_sqlite_row(&r));

        let record = {
            let mut guard = self.sessions.write().await;
            if let Some(session) = guard.get_mut(sid) {
                Self::check_gm_caller(
                    session,
                    sid,
                    caller_user_id,
                    is_gm_service,
                    "Only the session Game Master can modify GM memory persistence",
                )?;
                let tag_override = campaign_tag
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string);

                let mem_idx = session.gm_memories.iter().position(|m| m.memory_id == mid);
                let updated = if let Some(idx) = mem_idx {
                    let mem = &mut session.gm_memories[idx];
                    mem.is_persistent = is_persistent;
                    mem.updated_at_us = now_us;
                    if let Some(tag) = tag_override {
                        mem.campaign_tag = tag;
                    }
                    mem.clone()
                } else if let Some(mut mem) = db_fallback {
                    mem.is_persistent = is_persistent;
                    mem.updated_at_us = now_us;
                    if let Some(tag) = tag_override {
                        mem.campaign_tag = tag;
                    }
                    session.gm_memories.push(mem.clone());
                    mem
                } else {
                    anyhow::bail!("GM memory note '{mid}' not found in '{sid}'");
                };

                if updated.memory_id.starts_with("mem_npc_")
                    && let Some(npc_name) = extract_npc_name_from_memory_title(&updated.title)
                {
                    session.gm_memories.retain(|m| {
                        m.memory_id == updated.memory_id
                            || !m.memory_id.starts_with("mem_npc_")
                            || extract_npc_name_from_memory_title(&m.title).as_deref()
                                != Some(npc_name.as_str())
                    });
                }
                updated
            } else if is_gm_service {
                let mut mem = db_fallback.ok_or_else(|| {
                    anyhow::anyhow!("GM memory note '{mid}' not found in '{sid}'")
                })?;
                mem.is_persistent = is_persistent;
                mem.updated_at_us = now_us;
                if let Some(tag) = campaign_tag
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    mem.campaign_tag = tag.to_string();
                }
                mem
            } else {
                anyhow::bail!("Session '{sid}' does not exist");
            }
        };

        if record.is_persistent {
            record.upsert_in_pool(self.db_pool()).await?;
        } else {
            let _ = sqlx::query(
                r#"
                DELETE FROM gm_memories
                WHERE memory_id = ?1
                  AND (session_id = ?2 OR (campaign_tag = ?3 COLLATE NOCASE AND author_user_id = ?4))
                "#,
            )
            .bind(&record.memory_id)
            .bind(sid)
            .bind(&session_ctag)
            .bind(&record.author_user_id)
            .execute(self.db_pool())
            .await;
            if record.memory_id.starts_with("mem_npc_")
                && let Some(npc_name) = extract_npc_name_from_memory_title(&record.title)
            {
                self.delete_duplicate_npc_memories_from_db(
                    sid,
                    &record.campaign_tag,
                    &npc_name,
                    None,
                )
                .await;
            }
        }

        self.sync_npc_persistence_from_memory(
            &record.memory_id,
            &record.title,
            sid,
            &record.campaign_tag,
            is_persistent,
        )
        .await;

        Ok(record)
    }

    /// Lists GM memory notes for `session_id` (enforcing GM/AI-GM visibility when a human GM is present).
    pub async fn list_session_gm_memories(
        &self,
        session_id: &str,
        caller_user_id: Option<&str>,
        is_gm_service: bool,
    ) -> anyhow::Result<(String, Vec<GmMemoryNoteRecord>)> {
        let sid = session_id.trim();
        let guard = self.sessions.read().await;
        if let Some(session) = guard.get(sid) {
            if Self::check_gm_caller(
                session,
                sid,
                caller_user_id,
                is_gm_service,
                "Non-GM callers cannot read GM memory notes",
            )
            .is_err()
            {
                // Preserve historical behavior: active non-GM participant receives empty list,
                // while non-participant returns Caller error.
                let uid = caller_user_id.unwrap_or("");
                if !session.roster.contains_key(uid) {
                    anyhow::bail!("Caller is not in session '{sid}'");
                }
                return Ok((session.campaign_tag.clone(), Vec::new()));
            }
            return Ok((session.campaign_tag.clone(), session.gm_memories.clone()));
        }
        drop(guard);

        if is_gm_service {
            let db_mems = self.load_persistent_gm_memories_from_db(sid, None).await;
            return Ok((sid.to_string(), db_mems));
        }
        anyhow::bail!("Session '{sid}' does not exist")
    }

    /// Deletes a GM memory note by `memory_id` from both in-memory session state and SQLite.
    pub async fn delete_session_gm_memory(
        &self,
        session_id: &str,
        caller_user_id: Option<&str>,
        is_gm_service: bool,
        memory_id: &str,
    ) -> anyhow::Result<bool> {
        let sid = session_id.trim();
        let mid = canonicalize_gm_memory_id(sid, memory_id);
        if is_campaign_default_id(&mid) {
            anyhow::bail!("Built-in campaign default memory notes cannot be deleted");
        }
        if !self.sessions.read().await.contains_key(sid) {
            let _ = self.rehydrate_session_from_db(sid).await;
        }
        let (removed_in_mem, mem_meta, session_ctag, host_uid) = {
            let mut guard = self.sessions.write().await;
            let session = guard
                .get_mut(sid)
                .ok_or_else(|| anyhow::anyhow!("Session '{sid}' does not exist"))?;
            let (ctag, huid) = Self::check_gm_caller(
                session,
                sid,
                caller_user_id,
                is_gm_service,
                "Only the session Game Master can delete GM memory notes",
            )?;
            let meta = session
                .gm_memories
                .iter()
                .find(|m| m.memory_id == mid)
                .map(|m| (m.title.clone(), m.campaign_tag.clone()));
            let prev_len = session.gm_memories.len();
            session.gm_memories.retain(|m| m.memory_id != mid);
            if mid.starts_with("mem_npc_")
                && let Some((ref title, _)) = meta
                && let Some(npc_name) = extract_npc_name_from_memory_title(title)
            {
                session.gm_memories.retain(|m| {
                    !m.memory_id.starts_with("mem_npc_")
                        || extract_npc_name_from_memory_title(&m.title).as_deref()
                            != Some(npc_name.as_str())
                });
            }
            (session.gm_memories.len() != prev_len, meta, ctag, huid)
        };

        let db_meta = if mem_meta.is_some() {
            mem_meta
        } else {
            sqlx::query(
                r#"
                SELECT title, campaign_tag FROM gm_memories
                WHERE memory_id = ?1
                  AND (session_id = ?2 OR (campaign_tag = ?3 COLLATE NOCASE AND author_user_id = ?4))
                "#,
            )
            .bind(&mid)
            .bind(sid)
            .bind(&session_ctag)
            .bind(&host_uid)
            .fetch_optional(self.db_pool())
            .await
            .ok()
            .flatten()
            .and_then(|r| {
                Some((
                    r.try_get::<String, _>("title").ok()?,
                    r.try_get::<String, _>("campaign_tag").ok()?,
                ))
            })
        };

        let res = sqlx::query(
            r#"
            DELETE FROM gm_memories
            WHERE memory_id = ?1
              AND (session_id = ?2 OR (campaign_tag = ?3 COLLATE NOCASE AND author_user_id = ?4))
            "#,
        )
        .bind(&mid)
        .bind(sid)
        .bind(&session_ctag)
        .bind(&host_uid)
        .execute(self.db_pool())
        .await?;

        if mid.starts_with("mem_npc_")
            && let Some((title, ctag)) = db_meta
            && let Some(npc_name) = extract_npc_name_from_memory_title(&title)
        {
            self.delete_duplicate_npc_memories_from_db(sid, &ctag, &npc_name, None)
                .await;
        }

        Ok(removed_in_mem || res.rows_affected() > 0)
    }

    /// Synchronizes a [`Participant`] into a [`CombatTrackerState`] if not already listed.
    pub fn sync_combatant_into_tracker(tracker: &mut CombatTrackerState, part: &Participant) {
        if !part.role.is_player_actor() {
            return;
        }
        if tracker
            .combatants
            .iter()
            .any(|c| c.entity_id == part.user_id)
        {
            return;
        }
        let idx = tracker.combatants.len() as i32;
        let ooda = (13 - idx).clamp(8, 16);
        let start_tick = satya_engine_core::compute_starting_tick(ooda, 0, 0, ooda + 1, 12) as u32;
        tracker.combatants.push(CombatantTickEntry {
            entity_id: part.user_id.clone(),
            display_name: part.display_name.clone(),
            role_or_faction: format!("{:?}", part.role),
            ooda_score: ooda,
            next_action_tick: tracker.tick.max(start_tick) + (idx as u32) * 2,
            active_stance: Some(CombatStance::Stability.as_str().to_string()),
            fatigue_level: 0,
            wound_shock: 0,
            grid_x: Some(4 + (idx % 4) * 2),
            grid_y: Some(6 + (idx / 4) * 2),
            zone_label: Some("Core Sector".to_string()),
            visibility: MessageVisibility::Public,
            ..Default::default()
        });
    }

    /// Returns a role-filtered copy of [`CombatTrackerState`], stripping `GM_ONLY` combatants
    /// and combatants bound to `GM_ONLY` map tokens for non-GM viewers (including target references).
    #[must_use]
    pub fn filter_combat_tracker_for_viewer(
        tracker: &CombatTrackerState,
        active_map: Option<&GmMapUpdateRequest>,
        can_see_gm: bool,
    ) -> CombatTrackerState {
        if can_see_gm {
            return tracker.clone();
        }
        let mut hidden_ids: BTreeSet<String> = active_map
            .map(|map| {
                map.tokens
                    .iter()
                    .filter(|t| t.visibility == MessageVisibility::GmOnly)
                    .map(|t| t.entity_id.clone())
                    .collect()
            })
            .unwrap_or_default();
        for c in &tracker.combatants {
            if c.visibility == MessageVisibility::GmOnly {
                hidden_ids.insert(c.entity_id.clone());
            }
        }
        let mut filtered = tracker.clone();
        filtered.combatants.retain(|c| {
            c.visibility != MessageVisibility::GmOnly && !hidden_ids.contains(&c.entity_id)
        });
        for c in &mut filtered.combatants {
            if c.primary_target_id
                .as_ref()
                .is_some_and(|id| hidden_ids.contains(id))
            {
                c.primary_target_id = None;
            }
            c.engaged_opponent_ids
                .retain(|id| !hidden_ids.contains(id));
            c.selected_target_ids.retain(|id| !hidden_ids.contains(id));
        }
        filtered
    }

    /// Synchronizes tactical map tokens for active combatants onto `active_map`, initializing a
    /// procedural/grid tactical map when Action Mode (`combat_active == true`) is enabled and
    /// `active_map` is `None`.
    pub fn sync_or_generate_tactical_map_stub(
        session_id: &str,
        tracker: &CombatTrackerState,
        active_map: &mut Option<GmMapUpdateRequest>,
    ) -> bool {
        sync_combatants_onto_tactical_map(session_id, tracker, active_map).is_some()
    }

    /// Loads the persisted [`CombatTrackerState`] for `session_id` from SQLite, or initializes one.
    pub async fn load_or_init_combat_tracker(
        &self,
        session_id: &str,
        roster: &[Participant],
    ) -> CombatTrackerState {
        let sid = session_id.trim();
        if let Ok(Some(row)) =
            sqlx::query("SELECT state_json FROM session_combat_state WHERE session_id = ?1")
                .bind(sid)
                .fetch_optional(self.db_pool())
                .await
            && let Some(mut tracker) = row.get_json::<CombatTrackerState>("state_json")
        {
            for p in roster {
                Self::sync_combatant_into_tracker(&mut tracker, p);
            }
            return tracker;
        }

        let mut tracker = CombatTrackerState {
            session_id: sid.to_string(),
            combat_active: false,
            round: 1,
            tick: 0,
            combatants: Vec::new(),
            updated_at_us: Utc::now().timestamp_micros(),
            ..Default::default()
        };
        for p in roster {
            Self::sync_combatant_into_tracker(&mut tracker, p);
        }
        tracker
    }

    /// Returns the authoritative [`CombatTrackerState`] for `session_id`.
    pub async fn get_session_combat_tracker(&self, session_id: &str) -> Option<CombatTrackerState> {
        let sid = session_id.trim();
        if let Some(session) = self.sessions.read().await.get(sid) {
            return Some(session.combat_tracker.clone());
        }
        sqlx::query("SELECT state_json FROM session_combat_state WHERE session_id = ?1")
            .bind(sid)
            .fetch_optional(self.db_pool())
            .await
            .ok()
            .flatten()
            .and_then(|r| r.get_json::<CombatTrackerState>("state_json"))
    }

    /// Persists `tracker` JSON into the `session_combat_state` SQLite table.
    pub async fn persist_combat_tracker_to_db(
        &self,
        session_id: &str,
        tracker: &CombatTrackerState,
    ) {
        let sid = session_id.trim();
        let updated_at_us = if tracker.updated_at_us > 0 {
            tracker.updated_at_us
        } else {
            Utc::now().timestamp_micros()
        };
        if let Ok(json_str) = serde_json::to_string(tracker) {
            let _ = sqlx::query(
                r#"
                INSERT INTO session_combat_state (session_id, state_json, updated_at_us)
                VALUES (?1, ?2, ?3)
                ON CONFLICT(session_id) DO UPDATE SET
                    state_json = excluded.state_json,
                    updated_at_us = excluded.updated_at_us
                "#,
            )
            .bind(sid)
            .bind(json_str)
            .bind(updated_at_us)
            .execute(self.db_pool())
            .await;
        }
    }

    /// Updates the authoritative [`CombatTrackerState`] for `session_id` and persists it to SQLite.
    pub async fn update_session_combat_tracker(
        &self,
        session_id: &str,
        req: UpdateCombatTrackerRequest,
    ) -> anyhow::Result<CombatTrackerState> {
        let sid = session_id.trim();
        let now_us = Utc::now().timestamp_micros();
        let updated = {
            let mut guard = self.sessions.write().await;
            let session = guard
                .get_mut(sid)
                .ok_or_else(|| anyhow::anyhow!("Session '{sid}' does not exist"))?;
            let is_condition_only_update = req.is_condition_only();
            if let Some(ref eid) = req.entity_id
                && !session
                    .combat_tracker
                    .combatants
                    .iter()
                    .any(|c| c.entity_id == *eid || c.display_name.eq_ignore_ascii_case(eid))
                && let Some(player_part) = session
                    .roster
                    .get(eid)
                    .filter(|p| p.role.is_player_actor())
                    .cloned()
            {
                Self::sync_combatant_into_tracker(&mut session.combat_tracker, &player_part);
            }
            let tracker = &mut session.combat_tracker;
            if let Some(active) = req.combat_active {
                tracker.combat_active = active;
            }
            if let Some(ref mode) = req.combat_mode {
                tracker.combat_mode = Some(mode.clone());
            }
            if let Some(ref measure) = req.measure_band {
                tracker.measure_band = Some(measure.clone());
            }
            if let Some(dist_m) = req.ranged_distance_m {
                tracker.ranged_distance_m = Some(dist_m.max(0));
            }
            if let Some(cov) = req.ranged_cover_mod {
                tracker.ranged_cover_mod = Some(cov.max(0));
            }
            if let Some(delta) = req.tick_delta {
                if delta <= 0 {
                    tracker.round = 1;
                    tracker.tick = 1;
                    if req.combat_active.is_none() {
                        tracker.combat_active = true;
                    }
                } else {
                    tracker.tick += delta as u32;
                    tracker.round = 1 + (tracker.tick / 20);
                    tracker.combat_active = true;
                }
            }
            if let Some(ref eid) = req.entity_id {
                if let Some(entry) = tracker
                    .combatants
                    .iter_mut()
                    .find(|c| c.entity_id == *eid || c.display_name.eq_ignore_ascii_case(eid))
                {
                    if let Some(ref st) = req.active_stance {
                        entry.active_stance = Some(st.clone());
                    }
                    if let Some(nt) = req.next_action_tick {
                        entry.next_action_tick = nt;
                    }
                    if let Some(fat) = req.fatigue_level {
                        entry.fatigue_level = fat.max(0);
                    }
                    if let Some(ws) = req.wound_shock {
                        entry.wound_shock = ws.max(0);
                    }
                    if let Some(gx) = req.grid_x {
                        entry.grid_x = Some(gx);
                    }
                    if let Some(gy) = req.grid_y {
                        entry.grid_y = Some(gy);
                    }
                    if let Some(ref zl) = req.zone_label {
                        entry.zone_label = Some(zl.clone());
                    }
                    if let Some(ref p) = req.posture {
                        entry.posture = Some(p.clone());
                    }
                    if let Some(ref g) = req.ground_role {
                        entry.ground_role = Some(g.clone());
                    }
                    if let Some(ref o) = req.opening_tier {
                        entry.opening_tier = Some(o.clone());
                    }
                    if let Some(ref m) = req.morale_state {
                        entry.morale_state = Some(m.clone());
                    }
                    if let Some(cuf) = req.effective_cuf_n {
                        entry.effective_cuf_n = Some(cuf.min(6));
                    }
                    if let Some(crisis) = req.is_unoriented_crisis {
                        entry.is_unoriented_crisis = crisis;
                    }
                    if let Some(ref tech) = req.active_technique {
                        entry.active_technique = Some(tech.clone());
                    }
                    if let Some(tt) = req.triad_t {
                        entry.triad_t = Some(tt.max(0));
                    }
                    if let Some(tc) = req.triad_c {
                        entry.triad_c = Some(tc.max(0));
                    }
                    if let Some(tf) = req.triad_f {
                        entry.triad_f = Some(tf.max(0));
                    }
                    if let Some(pag) = req.post_action_guard {
                        entry.post_action_guard = Some(pag.max(0));
                    }
                    if let Some(exp) = req.commitment_exposure {
                        entry.commitment_exposure = Some(exp.max(0));
                    }
                    if let Some(ref mw) = req.melee_weapon_id {
                        entry.melee_weapon_id = (!mw.trim().is_empty()).then(|| mw.clone());
                    }
                    if let Some(ref grip) = req.weapon_grip {
                        entry.weapon_grip = Some(grip.clone());
                    }
                    if let Some(ref fw) = req.firearm_preset_id {
                        entry.firearm_preset_id = Some(fw.clone());
                    }
                    if let Some(br) = req.ranged_braced {
                        entry.ranged_braced = br;
                    }
                    if let Some(ref pt) = req.primary_target_id {
                        let trimmed = pt.trim();
                        entry.primary_target_id = (!trimmed.is_empty()).then(|| trimmed.to_string());
                    }
                    if let Some(ref engaged) = req.engaged_opponent_ids {
                        entry.engaged_opponent_ids = sanitize_unique_target_ids(engaged);
                    }
                    if let Some(ref selected) = req.selected_target_ids {
                        entry.selected_target_ids = sanitize_unique_target_ids(selected);
                    }
                } else {
                    let idx = tracker.combatants.len() as i32;
                    let ooda = (12 - idx).clamp(8, 16);
                    let start_tick =
                        satya_engine_core::compute_starting_tick(ooda, 0, 0, ooda + 1, 12) as u32;
                    tracker.combatants.push(CombatantTickEntry {
                        entity_id: eid.clone(),
                        display_name: eid.clone(),
                        role_or_faction: "NPC".to_string(),
                        ooda_score: ooda,
                        next_action_tick: req
                            .next_action_tick
                            .unwrap_or_else(|| tracker.tick.max(start_tick)),
                        active_stance: req
                            .active_stance
                            .clone()
                            .or_else(|| Some(CombatStance::Stability.as_str().to_string())),
                        fatigue_level: req.fatigue_level.unwrap_or(0).max(0),
                        wound_shock: req.wound_shock.unwrap_or(0).max(0),
                        grid_x: req.grid_x.or(Some(12 - (idx % 3) * 2)),
                        grid_y: req.grid_y.or(Some(5 + (idx / 3) * 2)),
                        zone_label: req
                            .zone_label
                            .clone()
                            .or_else(|| Some("Entry Bulkhead".to_string())),
                        visibility: MessageVisibility::Public,
                        posture: req.posture.clone(),
                        ground_role: req.ground_role.clone(),
                        opening_tier: req.opening_tier.clone(),
                        morale_state: req.morale_state.clone(),
                        effective_cuf_n: req.effective_cuf_n.map(|v| v.min(6)),
                        is_unoriented_crisis: req.is_unoriented_crisis.unwrap_or(false),
                        active_technique: req.active_technique.clone(),
                        triad_t: req.triad_t.map(|v| v.max(0)),
                        triad_c: req.triad_c.map(|v| v.max(0)),
                        triad_f: req.triad_f.map(|v| v.max(0)),
                        post_action_guard: req.post_action_guard.map(|v| v.max(0)),
                        commitment_exposure: req.commitment_exposure.map(|v| v.max(0)),
                        melee_weapon_id: req
                            .melee_weapon_id
                            .clone()
                            .filter(|s| !s.trim().is_empty()),
                        weapon_grip: req.weapon_grip.clone(),
                        firearm_preset_id: req.firearm_preset_id.clone(),
                        ranged_braced: req.ranged_braced.unwrap_or(false),
                        primary_target_id: req
                            .primary_target_id
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string),
                        engaged_opponent_ids: req
                            .engaged_opponent_ids
                            .as_deref()
                            .map(sanitize_unique_target_ids)
                            .unwrap_or_default(),
                        selected_target_ids: req
                            .selected_target_ids
                            .as_deref()
                            .map(sanitize_unique_target_ids)
                            .unwrap_or_default(),
                    });
                }
            }
            tracker.updated_at_us = now_us;
            let snap = tracker.clone();
            if !is_condition_only_update {
                let _ = sync_combatants_onto_tactical_map(sid, &snap, &mut session.active_map);
            }
            snap
        };

        self.persist_combat_tracker_to_db(sid, &updated).await;

        Ok(updated)
    }

    /// Loads player [`CharacterSheetRecord`]s from SQLite bound to participants in `roster`,
    /// excluding NPC statblocks (`npc_*` or present in `session_npcs`).
    pub async fn load_session_characters_from_db(
        &self,
        _session_id: &str,
        roster: &[Participant],
    ) -> Vec<CharacterSheetRecord> {
        let Ok(rows) =
            sqlx::query("SELECT sheet_json FROM characters ORDER BY updated_at_us DESC LIMIT 50")
                .fetch_all(self.db_pool())
                .await
        else {
            return Vec::new();
        };

        let npc_ids: HashSet<String> =
            sqlx::query_scalar::<_, String>("SELECT character_id FROM session_npcs")
                .fetch_all(self.db_pool())
                .await
                .unwrap_or_default()
                .into_iter()
                .collect();

        let roster_user_ids: HashSet<&str> = roster.iter().map(|p| p.user_id.as_str()).collect();
        let roster_char_ids: HashSet<&str> = roster
            .iter()
            .filter_map(|p| p.character_id.as_deref())
            .collect();

        let mut sheets = Vec::new();
        for row in rows {
            let Some(sheet) = row.get_json::<CharacterSheetRecord>("sheet_json") else {
                continue;
            };
            if sheet.character_id.starts_with("npc_") || npc_ids.contains(&sheet.character_id) {
                continue;
            }
            let matches_session = roster_char_ids.contains(sheet.character_id.as_str())
                || roster_user_ids.contains(sheet.owner_user_id.as_str());
            if matches_session {
                sheets.push(sheet);
            }
        }
        sheets
    }
}

fn sanitize_unique_target_ids(raw: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(raw.len());
    for item in raw {
        let trimmed = item.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

#[cfg(test)]
mod combat_target_tests {
    use super::*;

    #[test]
    fn test_filter_combat_tracker_scrubs_gm_only_targets_for_players() {
        let tracker = CombatTrackerState {
            session_id: "sess-1".to_string(),
            combat_active: true,
            round: 1,
            tick: 4,
            combatants: vec![
                CombatantTickEntry {
                    entity_id: "u-p1".to_string(),
                    display_name: "Sara".to_string(),
                    primary_target_id: Some("npc-ambush".to_string()),
                    engaged_opponent_ids: vec![
                        "npc-sentry".to_string(),
                        "npc-ambush".to_string(),
                    ],
                    selected_target_ids: vec![
                        "npc-sentry".to_string(),
                        "npc-ambush".to_string(),
                    ],
                    ..Default::default()
                },
                CombatantTickEntry {
                    entity_id: "npc-sentry".to_string(),
                    display_name: "Sentry".to_string(),
                    visibility: MessageVisibility::Public,
                    ..Default::default()
                },
                CombatantTickEntry {
                    entity_id: "npc-ambush".to_string(),
                    display_name: "Hidden Ambush".to_string(),
                    visibility: MessageVisibility::GmOnly,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let player_view =
            AuthAndSessionManager::filter_combat_tracker_for_viewer(&tracker, None, false);
        assert_eq!(player_view.combatants.len(), 2);
        let sara = &player_view.combatants[0];
        assert!(sara.primary_target_id.is_none());
        assert_eq!(sara.engaged_opponent_ids, vec!["npc-sentry".to_string()]);
        assert_eq!(sara.selected_target_ids, vec!["npc-sentry".to_string()]);

        let gm_view =
            AuthAndSessionManager::filter_combat_tracker_for_viewer(&tracker, None, true);
        assert_eq!(gm_view.combatants.len(), 3);
        assert_eq!(
            gm_view.combatants[0].primary_target_id.as_deref(),
            Some("npc-ambush")
        );
    }
}
