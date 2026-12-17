//! Character Sheet Persistence Vault (`SQLite` + `~/Satya/characters/*.satyachar` + Apache Iggy
//! `character-sheets` topic -> PyLance), `.satyachar` Binary Export/Import (`showSaveFilePicker`),
//! Anti-Cheat Verification Badge, and Multimodal Asset Attachments (Portraits, Tokens, PDFs, 3D `.glb`).
//!
//! Pure record conversion and offline `.satyachar` Avro framing live in
//! [`crate::wasm_client::character_sheet_record`] and are re-exported here.

use crate::wasm_client::character_sheet::{
    CharacterSheetState, render_character_sheet, sync_character_sheet_toolbar_dom,
};
pub use crate::wasm_client::character_sheet_record::*;
use crate::wasm_client::chat_and_ttrpg::append_system_notice;
pub use crate::wasm_client::dom::encode_base64_bytes;
use crate::wasm_client::dom::{escape_html, fetch_json, select_value, set_text, slugify_identifier};
pub(crate) use crate::wasm_client::dom::{
    prompt_save_bytes as prompt_save_satyachar_bytes, read_first_file_bytes,
};
use crate::wasm_client::state::{with_state, with_state_mut};
use satya_schema::{
    BindCharacterSessionRequest, CharacterAssetKind, CharacterListResponse, CharacterSheetRecord,
    CharacterVerificationStatus, ImportCharacterRequest, SaveCharacterRequest,
    SaveCharacterResponse, UploadCharacterAssetRequest,
};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[derive(Debug, Default)]
struct CharacterAutosaveState {
    in_flight: bool,
    dirty: bool,
}

thread_local! {
    static CHAR_AUTOSAVE_STATE: RefCell<CharacterAutosaveState> =
        RefCell::new(CharacterAutosaveState::default());
}

/// Returns `true` when the active Character Sheet should automatically sync status/equipment changes to the session.
#[must_use]
pub fn should_autosave_character_to_session(
    auth_token: Option<&str>,
    session_id: Option<&str>,
    sheet: &CharacterSheetState,
) -> bool {
    let Some(sid) = session_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    auth_token.is_some_and(|t| !t.trim().is_empty())
        && !sheet.is_unselected()
        && sheet.bound_session_id.as_deref() == Some(sid)
}

/// Resets the coalesced character sheet auto-save state (used on logout or tests).
pub fn reset_character_autosave_state() {
    CHAR_AUTOSAVE_STATE.with(|c| {
        let mut st = c.borrow_mut();
        st.in_flight = false;
        st.dirty = false;
    });
}

/// Coalesces and persists Character Sheet status, equipment, and notes to `POST /api/characters`
/// bound to the active session when signed in and connected to a session.
pub fn schedule_session_character_autosave() {
    let eligible = with_state(|st| {
        should_autosave_character_to_session(
            st.auth_token.as_deref(),
            st.session_id.as_deref(),
            &st.character_sheet,
        )
    });
    if !eligible {
        return;
    }
    let should_spawn = CHAR_AUTOSAVE_STATE.with(|c| {
        let mut st = c.borrow_mut();
        st.dirty = true;
        if st.in_flight {
            false
        } else {
            st.in_flight = true;
            true
        }
    });
    if !should_spawn {
        return;
    }

    #[cfg(target_arch = "wasm32")]
    spawn_local(async move {
        loop {
            let has_more = CHAR_AUTOSAVE_STATE.with(|c| {
                let mut st = c.borrow_mut();
                if st.dirty {
                    st.dirty = false;
                    true
                } else {
                    st.in_flight = false;
                    false
                }
            });
            if !has_more {
                break;
            }
            let snapshot = with_state(|st| {
                if !should_autosave_character_to_session(
                    st.auth_token.as_deref(),
                    st.session_id.as_deref(),
                    &st.character_sheet,
                ) {
                    return None;
                }
                let uid = st
                    .user
                    .as_ref()
                    .map(|u| u.user_id.clone())
                    .unwrap_or_else(|| "local-operator".to_string());
                Some((
                    st.auth_token.clone()?,
                    st.session_id.clone()?,
                    st.character_sheet.to_character_sheet_record(&uid),
                ))
            });
            let Some((tok, sid, record)) = snapshot else {
                CHAR_AUTOSAVE_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    st.in_flight = false;
                    st.dirty = false;
                });
                break;
            };
            let req = SaveCharacterRequest {
                character: record,
                session_id: Some(sid),
                bind_to_session: true,
            };
            match fetch_json::<_, SaveCharacterResponse>(
                "POST",
                "/api/characters",
                Some(&tok),
                Some(&req),
            )
            .await
            {
                Ok(resp) => {
                    let feedback = format!(
                        "Auto-saved '{}' status to session",
                        resp.character.character_name
                    );
                    with_state_mut(|st| {
                        st.character_sheet.local_satya_file_path = Some(resp.local_file_path);
                        st.character_sheet.vault_feedback = feedback.clone();
                        st.character_sheet.upsert_vault_record(resp.character);
                    });
                    set_text("char-sheet-vault-feedback", &feedback);
                }
                Err(err) => {
                    let feedback = format!("Session auto-save failed: {err}");
                    with_state_mut(|st| {
                        st.character_sheet.vault_feedback = feedback.clone();
                    });
                    set_text("char-sheet-vault-feedback", &feedback);
                    CHAR_AUTOSAVE_STATE.with(|c| {
                        let mut st = c.borrow_mut();
                        st.in_flight = false;
                        st.dirty = false;
                    });
                    break;
                }
            }
        }
    });

    #[cfg(not(target_arch = "wasm32"))]
    reset_character_autosave_state();
}

/// Formats the Anti-Cheat Verification Badge HTML (`VERIFIED_OFFICIAL`, `LEGAL_CUSTOM`, `TAMPERED_OR_OVER_BUDGET`).
#[must_use]
pub fn format_verification_badge_html(sheet: &CharacterSheetState) -> String {
    format_verification_badge_with_id_html(sheet, Some("char-sheet-verification-badge"))
}

/// Formats the Anti-Cheat Verification Badge HTML with an optional `id` attribute so multiple
/// placements in the same DOM never collide on `id="char-sheet-verification-badge"`.
#[must_use]
pub fn format_verification_badge_with_id_html(
    sheet: &CharacterSheetState,
    elem_id: Option<&str>,
) -> String {
    let id_attr = match elem_id {
        Some(id) => format!(r#" id="{}""#, escape_html(id)),
        None => String::new(),
    };
    match sheet.verification_status {
        CharacterVerificationStatus::VerifiedOfficial => format!(
            r#"<span{id_attr} class="pill pill-active" title="Server HMAC-SHA256 verified and all Satya Engine budgets/DAG gates passed">Verified Official · Satya Signed</span>"#
        ),
        CharacterVerificationStatus::LegalCustom => format!(
            r#"<span{id_attr} class="pill pill-iggy" title="All Satya Engine Characteristic, Aptitude, SP Ledger, and Skill DAG gates passed">Legal Custom · Engine Audited</span>"#
        ),
        CharacterVerificationStatus::TamperedOrOverBudget => {
            let reason = if sheet.audit_violations.is_empty() {
                "Failed anti-cheat audit".to_string()
            } else {
                escape_html(&sheet.audit_violations.join(" | "))
            };
            format!(
                r#"<span{id_attr} class="pill pill-danger" title="{reason}">Tampered / Over-Budget</span>"#
            )
        }
    }
}

/// Formats the Character Persistence Vault, `.satyachar` Export/Import, and Multimodal Assets panel.
#[must_use]
pub fn format_character_vault_and_assets_html(sheet: &CharacterSheetState) -> String {
    let badge_html = format_verification_badge_html(sheet);
    let saved_opts: String = if sheet.saved_vault_list.is_empty() {
        r#"<option value="">-- Click 'Refresh Vault' or 'Save to Vault' --</option>"#.to_string()
    } else {
        sheet
            .saved_vault_list
            .iter()
            .map(|c| {
                let sel = if c.character_id == sheet.character_id {
                    " selected"
                } else {
                    ""
                };
                let v_tag = match c.verification_status {
                    CharacterVerificationStatus::VerifiedOfficial => "Verified",
                    CharacterVerificationStatus::LegalCustom => "Legal Custom",
                    CharacterVerificationStatus::TamperedOrOverBudget => "Tampered/Over-Budget",
                };
                format!(
                    r#"<option value="{id}"{sel}>{name} ({role} · {v_tag})</option>"#,
                    id = escape_html(&c.character_id),
                    name = escape_html(&c.character_name),
                    role = escape_html(&c.callsign_or_role),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let violations_html = if sheet.audit_violations.is_empty() {
        String::new()
    } else {
        let items: String = sheet
            .audit_violations
            .iter()
            .map(|v| format!("<li>{}</li>", escape_html(v)))
            .collect::<Vec<_>>()
            .join("");
        format!(
            r#"<div class="feedback-box feedback-error"><strong>Anti-Cheat Audit Findings:</strong><ul>{items}</ul></div>"#
        )
    };

    let local_path_note = sheet
        .local_satya_file_path
        .as_deref()
        .map(|p| {
            format!(
                r#"<span class="pill pill-iggy" title="Saved to local home folder">Local File: {}</span>"#,
                escape_html(p)
            )
        })
        .unwrap_or_default();

    let feedback_html = if sheet.vault_feedback.trim().is_empty() {
        String::new()
    } else {
        format!(
            r#"<div id="char-sheet-vault-feedback" class="stat-note">{}</div>"#,
            escape_html(&sheet.vault_feedback)
        )
    };

    let assets_rows: String = if sheet.assets.is_empty() {
        r#"<tr><td colspan="5" class="subtitle">No multimodal assets attached yet. Upload a character portrait (PNG/WebP), tactical token, backstory PDF, or 3D miniature (`.glb`).</td></tr>"#.to_string()
    } else {
        sheet
            .assets
            .iter()
            .map(|a| {
                let kind_lbl = match a.asset_kind {
                    CharacterAssetKind::PortraitImage => "Portrait Image",
                    CharacterAssetKind::TacticalToken => "Tactical Token",
                    CharacterAssetKind::DossierPdf => "Backstory / Dossier PDF",
                    CharacterAssetKind::Model3dGlb => "3D Miniature (.glb)",
                };
                let kb = (a.size_bytes as f64) / 1024.0;
                let valid_sha = a.sha256_hex.len() == 64
                    && a.sha256_hex.bytes().all(|b| b.is_ascii_hexdigit());
                let sha_short = if valid_sha {
                    escape_html(&a.sha256_hex.chars().take(12).collect::<String>())
                } else {
                    "invalid-sha".to_string()
                };
                let cid_js =
                    crate::wasm_client::dom::escape_js_single_quoted_attr(&sheet.character_id);
                let aid_js = crate::wasm_client::dom::escape_js_single_quoted_attr(&a.asset_id);
                let fname_js = crate::wasm_client::dom::escape_js_single_quoted_attr(&a.filename);
                format!(
                    r#"<tr>
                        <td><span class="pill pill-iggy">{kind_lbl}</span></td>
                        <td><strong>{fname}</strong></td>
                        <td class="mono">{mime} · {kb:.1} KB</td>
                        <td class="mono">{sha_short}…</td>
                        <td><button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaOpenCharacterAsset('{cid_js}', '{aid_js}', '{fname_js}')">Open / Download</button></td>
                    </tr>"#,
                    fname = escape_html(&a.filename),
                    mime = escape_html(&a.mime_type),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let is_bound = sheet.is_session_bound();
    let staged_pill_html = if is_bound {
        String::new()
    } else {
        format!(
            r#"<span class="pill pill-muted">Staged: {} · Not Bound to Active Session</span>"#,
            escape_html(&sheet.character_name)
        )
    };
    let close_btn_html = if is_bound {
        r#"<button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetToggleVault()">Close Vault</button>"#
            .to_string()
    } else {
        String::new()
    };
    let bind_btn_class = if is_bound {
        "btn btn-sm btn-secondary"
    } else {
        "btn btn-sm btn-accent"
    };

    format!(
        r#"<section id="char-sheet-vault-bar" class="char-sheet-section" aria-label="Character Persistence Vault, .satyachar Export/Import &amp; Multimodal Assets">
            <div class="char-section-header">
                <div>
                    <h3>Character Vault</h3>
                </div>
                <div class="btn-row-compact">
                    {staged_pill_html}
                    {badge_html}
                    {local_path_note}
                    {close_btn_html}
                </div>
            </div>

            {violations_html}

            <div class="char-tables-two-col">
                <div class="char-table-card">
                    <div class="char-table-title">
                        <span>Save, Export &amp; Import</span>
                        <span class="pill pill-muted">CharacterSheet v5 · CRC-64-AVRO + HMAC-SHA256</span>
                    </div>
                    <div class="model-controls-row">
                        <button type="button" id="char-sheet-save-vault-btn" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetSaveToVault()">
                            Save to Vault &amp; ~/Satya
                        </button>
                        <button type="button" id="char-sheet-export-btn" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetExportFile()">
                            Export .satyachar File…
                        </button>
                        <button type="button" id="char-sheet-bind-session-btn" class="{bind_btn_class}" onclick="window.satyaCharSheetBindSession()">
                            Bind to Active Session
                        </button>
                    </div>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-sheet-import-file-input">
                            <span>Import <code>.satyachar</code> Bundle</span>
                            <input
                                id="char-sheet-import-file-input"
                                type="file"
                                accept=".satyachar,.bin,application/octet-stream"
                                onchange="window.satyaCharSheetImportFile()"
                            />
                        </label>
                    </div>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-sheet-vault-select">
                            <span>Saved Vault Characters</span>
                            <select id="char-sheet-vault-select">{saved_opts}</select>
                        </label>
                        <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetLoadSaved('')">Load &amp; Bind</button>
                        <button type="button" class="btn btn-sm btn-secondary" onclick="window.satyaCharSheetRefreshVault()">Refresh Vault</button>
                    </div>
                    {feedback_html}
                </div>

                <div class="char-table-card">
                    <div class="char-table-title">
                        <span>Character Assets</span>
                        <span class="pill pill-muted">{asset_count} Attached</span>
                    </div>
                    <div class="model-controls-row">
                        <label class="inline-label" for="char-asset-kind-select">
                            <span>Asset Type</span>
                            <select id="char-asset-kind-select">
                                <option value="PORTRAIT_IMAGE">Portrait Image (PNG / WebP / JPEG)</option>
                                <option value="TACTICAL_TOKEN">Tactical Map Token (PNG / WebP)</option>
                                <option value="DOSSIER_PDF">Backstory / Character Dossier (PDF)</option>
                                <option value="MODEL_3D_GLB">3D Character Miniature (.glb)</option>
                            </select>
                        </label>
                        <input
                            id="char-asset-file-input"
                            type="file"
                            accept="image/*,application/pdf,.glb,.gltf"
                        />
                        <button type="button" class="btn btn-sm btn-accent" onclick="window.satyaCharSheetUploadAsset()">
                            + Upload Asset
                        </button>
                    </div>
                    <div class="char-table-scroll">
                        <table id="char-sheet-assets-table" class="char-data-table">
                            <thead>
                                <tr>
                                    <th>Type</th>
                                    <th>Filename</th>
                                    <th>Format &amp; Size</th>
                                    <th>SHA-256</th>
                                    <th>Action</th>
                                </tr>
                            </thead>
                            <tbody>{assets_rows}</tbody>
                        </table>
                    </div>
                </div>
            </div>
        </section>"#,
        asset_count = sheet.assets.len(),
    )
}

/// Saves the current Character Sheet to the SQLite Vault, writes `~/Satya/characters/<slug>.satyachar`
/// in local mode, and publishes a `CHARACTER_CREATED` / `CHARACTER_UPDATED` event to the Apache Iggy
/// `character-sheets` topic.
#[wasm_bindgen]
pub fn satya_char_sheet_save_to_vault() {
    spawn_local(async move {
        let (tok_opt, session_id, user_id, record): (
            Option<String>,
            Option<String>,
            String,
            CharacterSheetRecord,
        ) = with_state(|st| {
            let uid = st
                .user
                .as_ref()
                .map(|u| u.user_id.clone())
                .unwrap_or_else(|| "local-operator".to_string());
            (
                st.auth_token.clone(),
                st.session_id.clone(),
                uid.clone(),
                st.character_sheet.to_character_sheet_record(&uid),
            )
        });

        let Some(tok) = tok_opt else {
            with_state_mut(|st| {
                st.character_sheet.vault_feedback =
                    "Log in first (or click a Demo User in the top bar) to save to the Character Vault and ~/Satya/characters/."
                        .to_string();
            });
            render_character_sheet();
            return;
        };

        let req = SaveCharacterRequest {
            character: record,
            session_id: session_id.clone(),
            bind_to_session: session_id.is_some(),
        };
        match fetch_json::<_, SaveCharacterResponse>(
            "POST",
            "/api/characters",
            Some(&tok),
            Some(&req),
        )
        .await
        {
            Ok(resp) => {
                let name = resp.character.character_name.clone();
                let path_note = resp.local_file_path.clone();
                let should_sync_conditions = session_id.is_some();
                with_state_mut(|st| {
                    st.character_sheet
                        .apply_character_sheet_record(&resp.character);
                    if let Some(sid) = session_id {
                        st.character_sheet.bound_session_id = Some(sid);
                        st.character_sheet.vault_panel_open = false;
                    }
                    st.character_sheet.local_satya_file_path = Some(resp.local_file_path);
                    st.character_sheet.vault_feedback = format!(
                        "Saved '{}' ({:?}) to Vault & {} · Emitted CharacterSheetEvent to Iggy topic `character-sheets`.",
                        name, resp.character.verification_status, path_note
                    );
                    st.character_sheet.upsert_vault_record(resp.character);
                });
                append_system_notice(&format!(
                    "Saved character '{}' ({}) to Vault & {} (logged to Iggy `character-sheets`)",
                    name, user_id, path_note
                ));
                if should_sync_conditions {
                    render_character_sheet();
                    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
                    return;
                }
            }
            Err(err) => {
                with_state_mut(|st| {
                    st.character_sheet.vault_feedback = format!("Save failed: {err}");
                });
            }
        }
        render_character_sheet();
    });
}

/// Exports the current character as a signed `.satyachar` Avro binary file, prompting the user where
/// to save via `window.showSaveFilePicker` (defaulting to `<slug>.satyachar`) and logging
/// `CHARACTER_EXPORTED` to the Apache Iggy `character-sheets` topic.
#[wasm_bindgen]
pub fn satya_char_sheet_export_file() {
    spawn_local(async move {
        let (tok_opt, session_id, record): (Option<String>, Option<String>, CharacterSheetRecord) =
            with_state(|st| {
                let uid = st
                    .user
                    .as_ref()
                    .map(|u| u.user_id.clone())
                    .unwrap_or_else(|| "local-operator".to_string());
                (
                    st.auth_token.clone(),
                    st.session_id.clone(),
                    st.character_sheet.to_character_sheet_record(&uid),
                )
            });

        let slug = slugify_identifier(&record.character_name, "operator");
        let filename = format!("{slug}.satyachar");

        let mut exported_bytes: Option<Vec<u8>> = None;
        if let Some(tok) = tok_opt.as_deref() {
            let save_req = SaveCharacterRequest {
                character: record.clone(),
                session_id: session_id.clone(),
                bind_to_session: false,
            };
            if let Ok(saved) = fetch_json::<_, SaveCharacterResponse>(
                "POST",
                "/api/characters",
                Some(tok),
                Some(&save_req),
            )
            .await
            {
                let cid = saved.character.character_id.clone();
                with_state_mut(|st| {
                    st.character_sheet
                        .apply_character_sheet_record(&saved.character);
                    st.character_sheet.local_satya_file_path = Some(saved.local_file_path);
                    st.character_sheet.upsert_vault_record(saved.character);
                });
                let qs = session_id
                    .as_deref()
                    .map(|s| {
                        let enc_s: String = js_sys::encode_uri_component(s).into();
                        format!("?session_id={enc_s}")
                    })
                    .unwrap_or_default();
                let enc_cid: String = js_sys::encode_uri_component(&cid).into();
                let url = format!("/api/characters/{enc_cid}/export{qs}");
                exported_bytes = crate::wasm_client::dom::fetch_bytes("GET", &url, Some(tok))
                    .await
                    .ok();
            }
        }

        let bytes = exported_bytes.unwrap_or_else(|| {
            encode_offline_satyachar_bytes(&record, session_id.as_deref()).unwrap_or_default()
        });

        let saved_ok = prompt_save_satyachar_bytes(&filename, &bytes).await;
        with_state_mut(|st| {
            st.character_sheet.vault_feedback = if saved_ok {
                format!(
                    "Exported '{}' ({} bytes) · Logged CHARACTER_EXPORTED to Iggy topic `character-sheets`.",
                    filename,
                    bytes.len()
                )
            } else {
                format!("Prepared '{}' ({} bytes).", filename, bytes.len())
            };
        });
        render_character_sheet();
    });
}

/// Imports a `.satyachar` binary file selected via `#char-sheet-import-file-input`, verifies its
/// server HMAC-SHA256 and `satya-engine` legality, loads it into the Character Sheet, and emits
/// `CHARACTER_IMPORTED` to the Apache Iggy `character-sheets` topic.
#[wasm_bindgen]
pub fn satya_char_sheet_import_file() {
    spawn_local(async move {
        let Some((fname, _mime, bytes)) =
            read_first_file_bytes("char-sheet-import-file-input").await
        else {
            return;
        };
        let (tok_opt, session_id): (Option<String>, Option<String>) =
            with_state(|st| (st.auth_token.clone(), st.session_id.clone()));

        if let Some(tok) = tok_opt {
            let req = ImportCharacterRequest {
                satyachar_base64: encode_base64_bytes(&bytes),
                session_id: session_id.clone(),
                bind_to_session: session_id.is_some(),
            };
            match fetch_json::<_, SaveCharacterResponse>(
                "POST",
                "/api/characters/import",
                Some(&tok),
                Some(&req),
            )
            .await
            {
                Ok(resp) => {
                    let name = resp.character.character_name.clone();
                    let status = resp.character.verification_status;
                    with_state_mut(|st| {
                        st.character_sheet
                            .apply_character_sheet_record(&resp.character);
                        if session_id.is_some() {
                            st.character_sheet.bound_session_id = session_id.clone();
                            st.character_sheet.vault_panel_open = false;
                        }
                        st.character_sheet.local_satya_file_path = Some(resp.local_file_path);
                        st.character_sheet.vault_feedback = format!(
                            "Imported '{}' from {} ({:?}) · Logged CHARACTER_IMPORTED to Iggy topic `character-sheets`.",
                            name, fname, status
                        );
                        st.character_sheet.upsert_vault_record(resp.character);
                    });
                    append_system_notice(&format!(
                        "Imported character '{}' from {} (Anti-Cheat: {:?})",
                        name, fname, status
                    ));
                    render_character_sheet();
                    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
                    return;
                }
                Err(err) => {
                    with_state_mut(|st| {
                        st.character_sheet.vault_feedback = format!("Import failed: {err}");
                    });
                }
            }
        }

        if let Ok(rec) = decode_offline_satyachar_bytes(&bytes) {
            with_state_mut(|st| {
                st.character_sheet.apply_character_sheet_record(&rec);
                st.character_sheet.bound_session_id = None;
                st.character_sheet.vault_feedback = format!(
                    "Imported '{}' locally from {} (Anti-Cheat: {:?}). Log in to sync with Vault & Iggy.",
                    rec.character_name, fname, rec.verification_status
                );
            });
        }
        render_character_sheet();
        crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
    });
}

/// Fetches the logged-in player's saved characters from `GET /api/characters` and updates
/// the Character Vault list and Operator Dossier dropdown.
pub(crate) fn refresh_character_vault(show_feedback: bool) {
    spawn_local(async move {
        let tok_opt: Option<String> = with_state(|st| st.auth_token.clone());
        let Some(tok) = tok_opt else {
            if show_feedback {
                with_state_mut(|st| {
                    st.character_sheet.vault_feedback =
                        "Log in to list your saved characters from SQLite and ~/Satya/characters/."
                            .to_string();
                });
                render_character_sheet();
            }
            return;
        };
        if let Ok(resp) =
            fetch_json::<(), CharacterListResponse>("GET", "/api/characters", Some(&tok), None)
                .await
        {
            let count = resp.characters.len();
            let dir_note = resp.local_directory;
            let should_render_stage = with_state_mut(|st| {
                st.character_sheet.saved_vault_list = resp.characters;
                if show_feedback {
                    st.character_sheet.vault_feedback =
                        format!("Loaded {count} saved character(s) from Vault & {dir_note}.");
                }
                st.character_sheet.should_show_vault_panel()
            });
            if should_render_stage {
                render_character_sheet();
            } else {
                sync_character_sheet_toolbar_dom();
            }
        }
    });
}

/// Fetches the logged-in player's saved characters from `GET /api/characters` (SQLite + `~/Satya/characters/`).
#[wasm_bindgen]
pub fn satya_char_sheet_refresh_vault() {
    refresh_character_vault(true);
}

/// Toggles the Character Vault container when a session-bound character is active.
#[wasm_bindgen]
pub fn satya_char_sheet_toggle_vault() {
    let should_refresh = with_state_mut(|st| st.character_sheet.toggle_vault_panel());
    render_character_sheet();
    if should_refresh {
        refresh_character_vault(false);
    }
}

fn load_and_bind_vault_character(target_id: String) {
    let lookup = with_state(|st| {
        let found = st
            .character_sheet
            .saved_vault_list
            .iter()
            .find(|c| c.character_id == target_id)
            .cloned();
        (found, st.auth_token.clone(), st.session_id.clone())
    });
    let (Some(found), tok_opt, session_opt) = lookup else {
        sync_character_sheet_toolbar_dom();
        return;
    };

    if let (Some(tok), Some(sid)) = (tok_opt, session_opt) {
        let char_name = found.character_name.clone();
        set_text(
            "char-sheet-vault-feedback",
            &format!("Binding '{char_name}' to active session…"),
        );
        spawn_local(async move {
            let enc_id: String = js_sys::encode_uri_component(&target_id).into();
            let url = format!("/api/characters/{enc_id}/bind-session");
            let req = BindCharacterSessionRequest {
                session_id: sid.clone(),
            };
            match fetch_json::<_, SaveCharacterResponse>("POST", &url, Some(&tok), Some(&req)).await
            {
                Ok(resp) => {
                    let name = resp.character.character_name.clone();
                    let status = resp.character.verification_status;
                    let glb_load_info = resp
                        .character
                        .latest_glb_asset()
                        .map(|a| (resp.character.character_id.clone(), a.asset_id.clone(), a.filename.clone()));
                    with_state_mut(|st| {
                        st.character_sheet
                            .apply_character_sheet_record(&resp.character);
                        st.character_sheet.bound_session_id = Some(sid.clone());
                        st.character_sheet.vault_panel_open = false;
                        st.character_sheet.vault_feedback = format!(
                            "Loaded and bound '{name}' to active session '{sid}'."
                        );
                        st.character_sheet.upsert_vault_record(resp.character);
                    });
                    append_system_notice(&format!(
                        "Operator '{name}' bound to session '{sid}' (Anti-Cheat: {status:?})"
                    ));
                    render_character_sheet();
                    crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
                    if let Some((cid, aid, fname)) = glb_load_info {
                        hydrate_character_glb_asset_async(tok, cid, aid, fname);
                    }
                }
                Err(err) => {
                    with_state_mut(|st| {
                        st.character_sheet.vault_feedback =
                            format!("Failed to bind '{char_name}' to active session: {err}");
                    });
                    render_character_sheet();
                }
            }
        });
        return;
    }

    with_state_mut(|st| {
        let name = found.character_name.clone();
        st.character_sheet.apply_character_sheet_record(&found);
        st.character_sheet.bound_session_id = None;
        st.character_sheet.vault_feedback = format!(
            "Loaded '{name}' from Character Vault. Join or create a session to bind it and display the full sheet."
        );
    });
    render_character_sheet();
}

/// Selects a saved character from the Operator Dossier Vault dropdown and binds it to the active session.
#[wasm_bindgen]
pub fn satya_char_sheet_select_vault_character(character_id: String) {
    let target = character_id.trim().to_string();
    if target.is_empty() {
        sync_character_sheet_toolbar_dom();
        return;
    }
    load_and_bind_vault_character(target);
}

/// Loads a saved character from `saved_vault_list` into the active Character Sheet and binds it to the session.
#[wasm_bindgen]
pub fn satya_char_sheet_load_saved(character_id: String) {
    let target = if character_id.trim().is_empty() {
        select_value("char-sheet-vault-select")
    } else {
        character_id.trim().to_string()
    };
    if target.is_empty() {
        return;
    }
    load_and_bind_vault_character(target);
}

/// Binds the current character sheet to the active session (`POST /api/characters/{id}/bind-session`)
/// and emits `CHARACTER_BOUND_TO_SESSION` to the Apache Iggy `character-sheets` topic.
#[wasm_bindgen]
pub fn satya_char_sheet_bind_session() {
    spawn_local(async move {
        let (tok_opt, session_opt, char_id, char_name, is_saved_in_vault, record): (
            Option<String>,
            Option<String>,
            String,
            String,
            bool,
            CharacterSheetRecord,
        ) = with_state(|st| {
            let cid = if st.character_sheet.character_id.trim().is_empty() {
                format!("char-{}", st.character_sheet.preset_id)
            } else {
                st.character_sheet.character_id.clone()
            };
            let uid = st
                .user
                .as_ref()
                .map(|u| u.user_id.clone())
                .unwrap_or_else(|| "local-operator".to_string());
            let in_vault = st
                .character_sheet
                .saved_vault_list
                .iter()
                .any(|c| c.character_id == cid);
            (
                st.auth_token.clone(),
                st.session_id.clone(),
                cid,
                st.character_sheet.character_name.clone(),
                in_vault,
                st.character_sheet.to_character_sheet_record(&uid),
            )
        });
        let (Some(tok), Some(session_id)) = (tok_opt, session_opt) else {
            with_state_mut(|st| {
                st.character_sheet.vault_feedback =
                    "Log in and join/create a session first to bind this character to the session."
                        .to_string();
            });
            render_character_sheet();
            return;
        };

        let bind_res = if is_saved_in_vault {
            let enc_id: String = js_sys::encode_uri_component(&char_id).into();
            let url = format!("/api/characters/{enc_id}/bind-session");
            let req = BindCharacterSessionRequest {
                session_id: session_id.clone(),
            };
            match fetch_json::<_, SaveCharacterResponse>("POST", &url, Some(&tok), Some(&req)).await
            {
                Ok(resp) => Ok(resp),
                Err(_) => {
                    let save_req = SaveCharacterRequest {
                        character: record,
                        session_id: Some(session_id.clone()),
                        bind_to_session: true,
                    };
                    fetch_json::<_, SaveCharacterResponse>(
                        "POST",
                        "/api/characters",
                        Some(&tok),
                        Some(&save_req),
                    )
                    .await
                }
            }
        } else {
            let save_req = SaveCharacterRequest {
                character: record,
                session_id: Some(session_id.clone()),
                bind_to_session: true,
            };
            fetch_json::<_, SaveCharacterResponse>(
                "POST",
                "/api/characters",
                Some(&tok),
                Some(&save_req),
            )
            .await
        };

        match bind_res {
            Ok(resp) => {
                let bound_name = resp.character.character_name.clone();
                let status = resp.character.verification_status;
                with_state_mut(|st| {
                    st.character_sheet
                        .apply_character_sheet_record(&resp.character);
                    st.character_sheet.bound_session_id = Some(session_id.clone());
                    st.character_sheet.vault_panel_open = false;
                    if !resp.local_file_path.trim().is_empty() {
                        st.character_sheet.local_satya_file_path = Some(resp.local_file_path);
                    }
                    st.character_sheet.vault_feedback = format!(
                        "Bound '{bound_name}' to active session '{session_id}' · Emitted CHARACTER_BOUND_TO_SESSION to Iggy."
                    );
                    st.character_sheet.upsert_vault_record(resp.character);
                });
                append_system_notice(&format!(
                    "Operator '{}' bound to session '{}' (Anti-Cheat: {:?})",
                    char_name, session_id, status
                ));
                render_character_sheet();
                crate::wasm_client::combat_tracker::sync_character_sheet_conditions_to_roller_and_tracker();
                return;
            }
            Err(err) => {
                with_state_mut(|st| {
                    st.character_sheet.vault_feedback =
                        format!("Could not bind character to session ({err}).");
                });
            }
        }
        render_character_sheet();
    });
}

/// Uploads a multimodal asset (`PORTRAIT_IMAGE`, `TACTICAL_TOKEN`, `DOSSIER_PDF`, `MODEL_3D_GLB`)
/// to `POST /api/characters/{id}/assets`, registers `.glb` miniatures in the 3D viewer, and logs
/// `CHARACTER_ASSET_UPLOADED` to Apache Iggy.
#[wasm_bindgen]
pub fn satya_char_sheet_upload_asset() {
    spawn_local(async move {
        let Some((filename, mime_type, bytes)) =
            read_first_file_bytes("char-asset-file-input").await
        else {
            with_state_mut(|st| {
                st.character_sheet.vault_feedback =
                    "Choose an image, PDF, or .glb file first before clicking '+ Upload Asset'."
                        .to_string();
            });
            render_character_sheet();
            return;
        };
        let kind_str = select_value("char-asset-kind-select");
        let asset_kind = CharacterAssetKind::from_code_str(&kind_str);
        if asset_kind == CharacterAssetKind::Model3dGlb {
            let _ =
                crate::wasm_client::model_3d_wgpu::set_custom_glb_asset(&filename, bytes.clone());
            with_state_mut(|st| {
                if st.character_sheet.miniature_preset.is_none() {
                    st.character_sheet.miniature_preset = Some("custom_glb".to_string());
                }
            });
        }

        let (tok_opt, session_id, record): (Option<String>, Option<String>, CharacterSheetRecord) =
            with_state(|st| {
                let uid = st
                    .user
                    .as_ref()
                    .map(|u| u.user_id.clone())
                    .unwrap_or_else(|| "local-operator".to_string());
                (
                    st.auth_token.clone(),
                    st.session_id.clone(),
                    st.character_sheet.to_character_sheet_record(&uid),
                )
            });

        let Some(tok) = tok_opt else {
            with_state_mut(|st| {
                st.character_sheet.vault_feedback =
                    "Log in first to upload multimodal character assets to your dedicated Vault."
                        .to_string();
            });
            render_character_sheet();
            return;
        };

        let save_req = SaveCharacterRequest {
            character: record.clone(),
            session_id: session_id.clone(),
            bind_to_session: false,
        };
        let _ = fetch_json::<_, SaveCharacterResponse>(
            "POST",
            "/api/characters",
            Some(&tok),
            Some(&save_req),
        )
        .await;

        let enc_rec_id: String = js_sys::encode_uri_component(&record.character_id).into();
        let url = format!("/api/characters/{enc_rec_id}/assets");
        let req = UploadCharacterAssetRequest {
            asset_kind,
            filename: filename.clone(),
            mime_type,
            data_base64: encode_base64_bytes(&bytes),
            session_id,
        };
        match fetch_json::<_, SaveCharacterResponse>("POST", &url, Some(&tok), Some(&req)).await {
            Ok(resp) => {
                let asset_char_name = resp.character.character_name.clone();
                if matches!(
                    asset_kind,
                    CharacterAssetKind::TacticalToken | CharacterAssetKind::PortraitImage
                ) && let Some(new_asset) = resp.character.assets.last()
                {
                    let asset_url = format!(
                        "/api/characters/{}/assets/{}",
                        resp.character.character_id, new_asset.asset_id
                    );
                    crate::wasm_client::map_2d_art_overlay::cache_portrait_data_uri(
                        &asset_url,
                        &new_asset.mime_type,
                        &bytes,
                    );
                }
                with_state_mut(|st| {
                    st.character_sheet
                        .apply_character_sheet_record(&resp.character);
                    st.character_sheet.local_satya_file_path = Some(resp.local_file_path);
                    st.character_sheet.vault_feedback = format!(
                        "Uploaded asset '{}' ({} bytes) · Logged CHARACTER_ASSET_UPLOADED to Iggy `character-sheets`.",
                        filename,
                        bytes.len()
                    );
                    st.character_sheet.upsert_vault_record(resp.character);
                });
                append_system_notice(&format!(
                    "Attached multimodal asset '{}' ({:?}) to character '{}'",
                    filename, asset_kind, asset_char_name
                ));
                if matches!(
                    asset_kind,
                    CharacterAssetKind::TacticalToken
                        | CharacterAssetKind::PortraitImage
                        | CharacterAssetKind::Model3dGlb
                ) {
                    crate::wasm_client::map_token_spawner::sync_active_character_miniature_to_map();
                }
            }
            Err(err) => {
                with_state_mut(|st| {
                    st.character_sheet.vault_feedback = format!("Asset upload failed: {err}");
                });
            }
        }
        render_character_sheet();
    });
}

/// Fetches an authenticated character `.glb` asset and registers it in the shared custom `.glb` viewer/map slot.
fn hydrate_character_glb_asset_async(
    tok: String,
    character_id: String,
    asset_id: String,
    filename: String,
) {
    spawn_local(async move {
        let enc_cid: String = js_sys::encode_uri_component(&character_id).into();
        let enc_aid: String = js_sys::encode_uri_component(&asset_id).into();
        let url = format!("/api/characters/{enc_cid}/assets/{enc_aid}");
        if let Ok(bytes) = crate::wasm_client::dom::fetch_bytes("GET", &url, Some(&tok)).await
            && crate::wasm_client::model_3d_wgpu::set_custom_glb_asset(&filename, bytes).is_ok()
        {
            crate::wasm_client::map_3d::mark_map_wgpu_dirty();
            crate::wasm_client::map_3d::refresh_map_wgpu_if_active();
        }
    });
}

/// Fetches an authenticated character vault asset (`GET /api/characters/:id/assets/:asset_id`)
/// using the caller's bearer token and prompts the browser to save it locally.
#[wasm_bindgen]
pub fn satya_open_character_asset(character_id: String, asset_id: String, filename: String) {
    spawn_local(async move {
        let Some(tok) = with_state(|st| st.auth_token.clone()) else {
            with_state_mut(|st| {
                st.character_sheet.vault_feedback =
                    "Log in first to download character assets.".to_string();
            });
            render_character_sheet();
            return;
        };
        let cid = character_id.trim();
        let aid = asset_id.trim();
        if cid.is_empty() || aid.is_empty() {
            return;
        }
        let enc_cid: String = js_sys::encode_uri_component(cid).into();
        let enc_aid: String = js_sys::encode_uri_component(aid).into();
        let url = format!("/api/characters/{enc_cid}/assets/{enc_aid}");
        match crate::wasm_client::dom::fetch_bytes("GET", &url, Some(&tok)).await {
            Ok(bytes) => {
                let name = if filename.trim().is_empty() {
                    "asset.bin"
                } else {
                    filename.trim()
                };
                let _ = crate::wasm_client::dom::prompt_save_bytes(name, &bytes).await;
            }
            Err(err) => {
                with_state_mut(|st| {
                    st.character_sheet.vault_feedback = format!("Asset download failed: {err}");
                });
                render_character_sheet();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm_client::character_sheet::format_character_vault_dropdown_options_html;

    #[test]
    fn test_should_autosave_character_to_session_guards() {
        let empty = CharacterSheetState::empty();
        let unbound = CharacterSheetState::from_preset("sara_valkyrie");
        let mut bound = CharacterSheetState::from_preset("sara_valkyrie");
        bound.bound_session_id = Some("sess-1".to_string());

        assert!(!should_autosave_character_to_session(
            None,
            Some("sess-1"),
            &bound
        ));
        assert!(!should_autosave_character_to_session(
            Some("tok-1"),
            None,
            &bound
        ));
        assert!(!should_autosave_character_to_session(
            Some("   "),
            Some("sess-1"),
            &bound
        ));
        assert!(!should_autosave_character_to_session(
            Some("tok-1"),
            Some("sess-1"),
            &empty
        ));
        assert!(!should_autosave_character_to_session(
            Some("tok-1"),
            Some("sess-1"),
            &unbound
        ));
        assert!(!should_autosave_character_to_session(
            Some("tok-1"),
            Some("sess-other"),
            &bound
        ));
        assert!(should_autosave_character_to_session(
            Some("tok-1"),
            Some("sess-1"),
            &bound
        ));
    }

    #[test]
    fn test_session_binding_and_vault_toggle_helpers() {
        let mut sheet = CharacterSheetState::empty();
        assert!(!sheet.is_session_bound());
        assert!(sheet.should_show_vault_panel());
        assert!(sheet.toggle_vault_panel());
        assert!(!sheet.vault_panel_open);

        sheet = CharacterSheetState::from_preset("sara_valkyrie");
        assert!(!sheet.is_unselected());
        assert!(!sheet.is_session_bound());
        assert!(sheet.should_show_vault_panel());
        assert!(sheet.toggle_vault_panel());

        sheet.bound_session_id = Some("sess-42".to_string());
        assert!(sheet.is_session_bound());
        assert!(!sheet.should_show_vault_panel());
        assert!(sheet.toggle_vault_panel());
        assert!(sheet.should_show_vault_panel());
        assert!(!sheet.toggle_vault_panel());
        assert!(!sheet.should_show_vault_panel());
    }

    #[test]
    fn test_vault_dropdown_options_only_list_vault_records() {
        let mut sheet = CharacterSheetState::empty();
        let empty_opts = format_character_vault_dropdown_options_html(&sheet);
        assert!(empty_opts.contains(r#"<option value="" selected>Choose Character</option>"#));
        assert!(!empty_opts.contains("sara_valkyrie"));
        assert!(!empty_opts.contains("custom_wizard"));

        let sara_rec = CharacterSheetState::from_preset("sara_valkyrie")
            .to_character_sheet_record("usr-1");
        let mateo_rec = CharacterSheetState::from_preset("mateo_vance")
            .to_character_sheet_record("usr-1");
        sheet.upsert_vault_record(mateo_rec.clone());
        sheet.upsert_vault_record(sara_rec.clone());

        let populated_unselected = format_character_vault_dropdown_options_html(&sheet);
        assert!(populated_unselected.contains(r#"<option value="" selected>Choose Character</option>"#));
        assert!(populated_unselected.contains(&format!(r#"value="{}""#, sara_rec.character_id)));
        assert!(populated_unselected.contains(&format!(r#"value="{}""#, mateo_rec.character_id)));
        assert!(!populated_unselected.contains("priya_nair"));

        sheet.apply_character_sheet_record(&mateo_rec);
        let populated_selected = format_character_vault_dropdown_options_html(&sheet);
        assert!(!populated_selected.contains(r#"<option value="" selected>"#));
        assert!(populated_selected.contains(&format!(
            r#"<option value="{}" selected>"#,
            mateo_rec.character_id
        )));
    }
}
