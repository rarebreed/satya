//! Google OAuth (`drive.file` single-file scope), Google Picker API integration,
//! and URL/File-ID parsing helpers for the `GM_ONLY` Document Vault.

use crate::wasm_client::dom::{
    document, fetch_json, fetch_text, input_value, set_class, set_display, set_feedback,
    set_input_value, set_select_value, set_text, toggle_element_display, window,
};
use crate::wasm_client::gm_docs::satya_gm_doc_source_changed;
use crate::wasm_client::state::{with_state, with_state_mut};
use js_sys::Function;
use satya_schema::{GmDocumentSource, GoogleAuthLinkRequest, GoogleAuthStatusResponse};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

/// Extracts a clean Google Drive File ID (and optional inferred `GOOGLE_DOC` / `GOOGLE_SHEET` kind)
/// from either a raw File ID or a full `https://docs.google.com/.../d/<FILE_ID>/...` URL.
pub fn extract_google_drive_file_id_and_kind(raw_input: &str) -> (String, Option<&'static str>) {
    let trimmed = raw_input.trim();
    if trimmed.is_empty() {
        return (String::new(), None);
    }
    let inferred_kind = if trimmed.contains("docs.google.com/spreadsheets") {
        Some("GOOGLE_SHEET")
    } else if trimmed.contains("docs.google.com/document") {
        Some("GOOGLE_DOC")
    } else {
        None
    };

    if let Some(after_d) = trimmed.split("/d/").nth(1)
        && let Some(id_seg) = after_d.split(['/', '?', '#', '&']).next()
        && !id_seg.trim().is_empty()
    {
        return (id_seg.trim().to_string(), inferred_kind);
    }
    if let Some(after_id) = trimmed.split("id=").nth(1)
        && let Some(id_seg) = after_id.split(['&', '#', '/']).next()
        && !id_seg.trim().is_empty()
    {
        return (id_seg.trim().to_string(), inferred_kind);
    }
    (trimmed.to_string(), inferred_kind)
}

/// Synchronizes server-configured Google OAuth (`drive.file`) settings (`google_oauth_client_id`
/// and `google_picker_api_key`) from `GET /api/auth/google/status` after user authentication.
pub fn sync_google_auth_status_from_server() {
    spawn_local(async move {
        let Some(tok) = with_state(|st| st.auth_token.clone()) else {
            return;
        };
        if let Ok(status) = fetch_json::<(), GoogleAuthStatusResponse>(
            "GET",
            "/api/auth/google/status",
            Some(&tok),
            None,
        )
        .await
        {
            with_state_mut(|st| {
                st.google.linked = status.google_linked;
                if status.google_oauth_client_id.is_some() {
                    st.google.oauth_client_id = status.google_oauth_client_id.clone();
                }
                if status.google_picker_api_key.is_some() {
                    st.google.picker_api_key = status.google_picker_api_key.clone();
                }
            });
            if let Some(cid) = status.google_oauth_client_id.as_deref()
                && input_value("gm-google-client-id").trim().is_empty()
            {
                set_input_value("gm-google-client-id", cid);
            }
            if let Some(akey) = status.google_picker_api_key.as_deref()
                && input_value("gm-google-api-key").trim().is_empty()
            {
                set_input_value("gm-google-api-key", akey);
            }
            if status.google_linked {
                set_text(
                    "google-auth-status-pill",
                    "Google Linked (drive.file Scope)",
                );
                set_class("google-auth-status-pill", "pill pill-active");
            }
        }
    });
}

/// Links the authenticated user's Satya account to Google OAuth (`drive.file` single-file scope)
/// via `POST /api/auth/google`. If a Google Cloud OAuth Client ID is configured, launches Google Identity
/// Services (`google.accounts.oauth2.initTokenClient`) first; otherwise links in local development mode.
#[wasm_bindgen]
pub fn satya_link_google_account() {
    let client_id = resolved_google_client_id();
    let api_key = resolved_google_api_key();
    if !client_id.is_empty() {
        launch_browser_google_picker(&client_id, &api_key, false);
        return;
    }

    spawn_local(async move {
        let (auth_token, user) = with_state(|st| (st.auth_token.clone(), st.user.clone()));
        let (Some(tok), Some(u)) = (auth_token, user) else {
            set_feedback(
                "auth-feedback",
                "Please log in to your Satya account first before linking Google (`drive.file`).",
                true,
            );
            return;
        };

        let req = GoogleAuthLinkRequest {
            google_sub: format!("google-oidc-{}", u.username),
            google_display_hint: Some(u.display_name.clone()),
            access_token: Some(format!("ya29.drive-file-ephemeral-{}", u.user_id)),
        };

        match fetch_json::<_, GoogleAuthStatusResponse>(
            "POST",
            "/api/auth/google",
            Some(&tok),
            Some(&req),
        )
        .await
        {
            Ok(status) => {
                with_state_mut(|st| {
                    st.google.linked = status.google_linked;
                });
                set_text(
                    "google-auth-status-pill",
                    "Google Linked (drive.file Scope)",
                );
                set_class("google-auth-status-pill", "pill pill-active");
                set_feedback(
                    "auth-feedback",
                    "Linked Google identity (`drive.file` single-file scope). Personal email hidden from other players.",
                    false,
                );
            }
            Err(err) => set_feedback("auth-feedback", &err, true),
        }
    });
}

fn resolved_google_client_id() -> String {
    let ui_val = input_value("gm-google-client-id").trim().to_string();
    if !ui_val.is_empty() {
        return ui_val;
    }
    with_state(|st| st.google.oauth_client_id.clone().unwrap_or_default())
}

fn resolved_google_api_key() -> String {
    let ui_val = input_value("gm-google-api-key").trim().to_string();
    if !ui_val.is_empty() {
        return ui_val;
    }
    with_state(|st| st.google.picker_api_key.clone().unwrap_or_default())
}

/// Receives a live Google OAuth 2.0 `drive.file` access token from Google Identity Services in the browser
/// and links it to the caller's Satya account via `POST /api/auth/google`.
#[wasm_bindgen]
pub fn satya_receive_google_token(access_token: String) {
    let clean_tok = access_token.trim().to_string();
    if clean_tok.is_empty() {
        return;
    }
    with_state_mut(|st| {
        st.google.access_token = Some(clean_tok.clone());
        st.google.linked = true;
    });
    set_text(
        "google-auth-status-pill",
        "Google Linked (drive.file Scope)",
    );
    set_class("google-auth-status-pill", "pill pill-active");

    spawn_local(async move {
        let (auth_token, user) = with_state(|st| (st.auth_token.clone(), st.user.clone()));
        let (Some(tok), Some(u)) = (auth_token, user) else {
            return;
        };
        let req = GoogleAuthLinkRequest {
            google_sub: format!("google-oidc-{}", u.username),
            google_display_hint: Some(u.display_name),
            access_token: Some(clean_tok),
        };
        let _ = fetch_json::<_, GoogleAuthStatusResponse>(
            "POST",
            "/api/auth/google",
            Some(&tok),
            Some(&req),
        )
        .await;
    });
}

/// Receives a Google Doc or Google Sheet selected via the browser's `google.picker.PickerBuilder`
/// (`drive.file` single-file scope) along with its exported plain-text or CSV snapshot.
#[wasm_bindgen]
pub fn satya_receive_picked_google_doc(
    file_id: String,
    title: String,
    source_kind: String,
    content: String,
) {
    if !title.trim().is_empty() {
        set_input_value("gm-doc-title", title.trim());
    }
    let normalized_src = if source_kind == "GOOGLE_SHEET" {
        "GOOGLE_SHEET"
    } else {
        "GOOGLE_DOC"
    };
    set_select_value("gm-doc-source", normalized_src);
    set_input_value("gm-doc-google-id", file_id.trim());
    set_input_value("gm-doc-content", &content);
    satya_gm_doc_source_changed();
    set_feedback(
        "gm-doc-feedback",
        &format!(
            "Selected '{}' ({} chars) via Google Drive Picker (`drive.file`). Click 'Submit to GM Only' to share with the GM.",
            title.trim(),
            content.chars().count()
        ),
        false,
    );
}

/// Automatically extracts the Google Drive File ID (and switches `#gm-doc-source` between
/// `GOOGLE_DOC` and `GOOGLE_SHEET`) when the user pastes a full `https://docs.google.com/...` URL
/// into `#gm-doc-google-id`.
#[wasm_bindgen]
pub fn satya_gm_doc_url_changed() {
    let raw = input_value("gm-doc-google-id");
    let (clean_id, inferred_kind) = extract_google_drive_file_id_and_kind(&raw);
    if !clean_id.is_empty() && clean_id != raw {
        set_input_value("gm-doc-google-id", &clean_id);
        if let Some(kind) = inferred_kind {
            set_select_value("gm-doc-source", kind);
            satya_gm_doc_source_changed();
        }
        set_feedback(
            "gm-doc-feedback",
            &format!("Extracted Google Drive File ID: {clean_id}"),
            false,
        );
    }
}

/// Toggles visibility of `#gm-google-oauth-config-row` so the user can inspect or enter a
/// Google Cloud OAuth 2.0 Web Client ID and Google Picker API Key.
#[wasm_bindgen]
pub fn satya_toggle_google_oauth_config() {
    let _ = toggle_element_display("gm-google-oauth-config-row", "grid");
}

/// Opens Google's official `google.picker.PickerBuilder` modal (`drive.file` single-file scope)
/// so the user can click a Google Doc or Google Sheet in their Google Drive, grant single-file
/// read permission, and export its plain-text/CSV content into `#gm-doc-content`.
#[wasm_bindgen]
pub fn satya_open_google_drive_picker() {
    let client_id = resolved_google_client_id();
    let api_key = resolved_google_api_key();
    if client_id.is_empty() {
        set_display("gm-google-oauth-config-row", "grid");
        set_feedback(
            "gm-doc-feedback",
            "To open the live Google Drive Picker (`drive.file` single-file scope), enter your Google Cloud Web OAuth Client ID & Picker API Key above (or in `config/storage.toml`)—or download your Google Doc as .txt/.md (or Sheet as .csv) and use 'Choose Local File' above.",
            false,
        );
        return;
    }
    launch_browser_google_picker(&client_id, &api_key, true);
}

async fn load_external_script_no_eval(src: &str) -> Result<(), JsValue> {
    let Some(doc) = document() else {
        return Err(JsValue::from_str("missing document"));
    };
    let selector = format!("script[src=\"{src}\"]");
    if doc.query_selector(&selector).ok().flatten().is_some() {
        return Ok(());
    }
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let Ok(el) = doc.create_element("script") else {
            let _ = reject.call1(&JsValue::UNDEFINED, &JsValue::from_str("script create failed"));
            return;
        };
        let _ = el.set_attribute("src", src);
        let _ = el.set_attribute("async", "true");
        let on_load = Closure::once(move || {
            let _ = resolve.call0(&JsValue::UNDEFINED);
        });
        let on_err = Closure::once(move || {
            let _ = reject.call1(&JsValue::UNDEFINED, &JsValue::from_str("script load failed"));
        });
        if let Ok(script_el) = el.clone().dyn_into::<web_sys::HtmlElement>() {
            script_el.set_onload(Some(on_load.as_ref().unchecked_ref()));
            script_el.set_onerror(Some(on_err.as_ref().unchecked_ref()));
        }
        on_load.forget();
        on_err.forget();
        if let Ok(Some(head)) = doc.query_selector("head") {
            let _ = head.append_child(&el);
        }
    });
    let _ = JsFuture::from(promise).await?;
    Ok(())
}

fn open_google_picker_with_token(token: String, api_key: String) {
    let Some(win) = window() else {
        return;
    };
    satya_receive_google_token(token.clone());
    let Ok(gapi) = js_sys::Reflect::get(&win, &JsValue::from_str("gapi")) else {
        return;
    };
    let Ok(load_fn) = js_sys::Reflect::get(&gapi, &JsValue::from_str("load"))
        .and_then(|v| v.dyn_into::<Function>())
    else {
        return;
    };
    let on_picker_loaded = Closure::once(move || {
        let Some(win) = window() else {
            return;
        };
        let Ok(google_ns) = js_sys::Reflect::get(&win, &JsValue::from_str("google")) else {
            return;
        };
        let Ok(picker_ns) = js_sys::Reflect::get(&google_ns, &JsValue::from_str("picker")) else {
            return;
        };
        let Ok(view_id_ns) = js_sys::Reflect::get(&picker_ns, &JsValue::from_str("ViewId")) else {
            return;
        };
        let Ok(action_ns) = js_sys::Reflect::get(&picker_ns, &JsValue::from_str("Action")) else {
            return;
        };
        let picked_action = js_sys::Reflect::get(&action_ns, &JsValue::from_str("PICKED"))
            .unwrap_or(JsValue::UNDEFINED);
        let Ok(docs_view_ctor) =
            js_sys::Reflect::get(&picker_ns, &JsValue::from_str("DocsView"))
                .and_then(|v| v.dyn_into::<Function>())
        else {
            return;
        };
        let Ok(builder_ctor) =
            js_sys::Reflect::get(&picker_ns, &JsValue::from_str("PickerBuilder"))
                .and_then(|v| v.dyn_into::<Function>())
        else {
            return;
        };
        let doc_vid = js_sys::Reflect::get(&view_id_ns, &JsValue::from_str("DOCUMENTS"))
            .unwrap_or(JsValue::UNDEFINED);
        let sheet_vid = js_sys::Reflect::get(&view_id_ns, &JsValue::from_str("SPREADSHEETS"))
            .unwrap_or(JsValue::UNDEFINED);
        let Ok(docs_view) =
            js_sys::Reflect::construct(&docs_view_ctor, &js_sys::Array::of1(&doc_vid))
        else {
            return;
        };
        let Ok(sheets_view) =
            js_sys::Reflect::construct(&docs_view_ctor, &js_sys::Array::of1(&sheet_vid))
        else {
            return;
        };
        let Ok(builder) = js_sys::Reflect::construct(&builder_ctor, &js_sys::Array::new()) else {
            return;
        };

        let call_builder = |obj: &JsValue, method: &str, arg: &JsValue| -> JsValue {
            js_sys::Reflect::get(obj, &JsValue::from_str(method))
                .ok()
                .and_then(|v| v.dyn_into::<Function>().ok())
                .and_then(|f| f.call1(obj, arg).ok())
                .unwrap_or_else(|| obj.clone())
        };
        let builder = call_builder(&builder, "addView", &docs_view);
        let builder = call_builder(&builder, "addView", &sheets_view);
        let builder = call_builder(&builder, "setOAuthToken", &JsValue::from_str(&token));
        let token_cb = token.clone();
        let picker_cb = Closure::<dyn FnMut(JsValue)>::new(move |data: JsValue| {
            let action = js_sys::Reflect::get(&data, &JsValue::from_str("action"))
                .unwrap_or(JsValue::UNDEFINED);
            if action != picked_action {
                return;
            }
            let Ok(docs_val) = js_sys::Reflect::get(&data, &JsValue::from_str("docs")) else {
                return;
            };
            let docs = js_sys::Array::from(&docs_val);
            if docs.length() == 0 {
                return;
            }
            let doc_obj = docs.get(0);
            let doc_id = js_sys::Reflect::get(&doc_obj, &JsValue::from_str("id"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            let doc_name = js_sys::Reflect::get(&doc_obj, &JsValue::from_str("name"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_else(|| "Google Drive Document".to_string());
            let mime = js_sys::Reflect::get(&doc_obj, &JsValue::from_str("mimeType"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            let src_kind = if mime.contains("spreadsheet") {
                GmDocumentSource::GoogleSheet
            } else {
                GmDocumentSource::GoogleDoc
            };
            let src_kind_str = if src_kind == GmDocumentSource::GoogleSheet {
                "GOOGLE_SHEET".to_string()
            } else {
                "GOOGLE_DOC".to_string()
            };
            let tok_export = token_cb.clone();
            spawn_local(async move {
                let exported =
                    try_export_google_drive_file_in_browser(src_kind, &doc_id, &tok_export)
                        .await
                        .unwrap_or_default();
                satya_receive_picked_google_doc(doc_id, doc_name, src_kind_str, exported);
            });
        });
        let builder = call_builder(&builder, "setCallback", picker_cb.as_ref());
        picker_cb.forget();
        let builder = if api_key.trim().is_empty() {
            builder
        } else {
            call_builder(&builder, "setDeveloperKey", &JsValue::from_str(&api_key))
        };
        if let Ok(build_fn) = js_sys::Reflect::get(&builder, &JsValue::from_str("build"))
            .and_then(|v| v.dyn_into::<Function>())
            && let Ok(picker) = build_fn.call0(&builder)
            && let Ok(vis_fn) = js_sys::Reflect::get(&picker, &JsValue::from_str("setVisible"))
                .and_then(|v| v.dyn_into::<Function>())
        {
            let _ = vis_fn.call1(&picker, &JsValue::TRUE);
        }
    });
    let _ = load_fn.call2(&gapi, &JsValue::from_str("picker"), on_picker_loaded.as_ref());
    on_picker_loaded.forget();
}

fn launch_browser_google_picker(client_id: &str, api_key: &str, open_picker: bool) {
    let client_id_owned = client_id.to_string();
    let api_key_owned = api_key.to_string();
    spawn_local(async move {
        if load_external_script_no_eval("https://accounts.google.com/gsi/client")
            .await
            .is_err()
        {
            return;
        }
        if open_picker
            && load_external_script_no_eval("https://apis.google.com/js/api.js")
                .await
                .is_err()
        {
            return;
        }
        if open_picker
            && let Some(cached_tok) = with_state(|st| st.google.access_token.clone())
        {
            open_google_picker_with_token(cached_tok, api_key_owned);
            return;
        }
        let Some(win) = window() else {
            return;
        };
        let Ok(google_ns) = js_sys::Reflect::get(&win, &JsValue::from_str("google")) else {
            return;
        };
        let Ok(accounts_ns) = js_sys::Reflect::get(&google_ns, &JsValue::from_str("accounts"))
        else {
            return;
        };
        let Ok(oauth2_ns) = js_sys::Reflect::get(&accounts_ns, &JsValue::from_str("oauth2"))
        else {
            return;
        };
        let Ok(init_fn) = js_sys::Reflect::get(&oauth2_ns, &JsValue::from_str("initTokenClient"))
            .and_then(|v| v.dyn_into::<Function>())
        else {
            return;
        };

        let opts = js_sys::Object::new();
        let _ = js_sys::Reflect::set(
            &opts,
            &JsValue::from_str("client_id"),
            &JsValue::from_str(&client_id_owned),
        );
        let _ = js_sys::Reflect::set(
            &opts,
            &JsValue::from_str("scope"),
            &JsValue::from_str("https://www.googleapis.com/auth/drive.file"),
        );
        let api_for_cb = api_key_owned.clone();
        let token_cb = Closure::<dyn FnMut(JsValue)>::new(move |resp: JsValue| {
            let tok = js_sys::Reflect::get(&resp, &JsValue::from_str("access_token"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            if tok.trim().is_empty() {
                return;
            }
            if open_picker {
                open_google_picker_with_token(tok, api_for_cb.clone());
            } else {
                satya_receive_google_token(tok);
            }
        });
        let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("callback"), token_cb.as_ref());
        token_cb.forget();

        let Ok(token_client) = init_fn.call1(&oauth2_ns, &opts) else {
            return;
        };
        if let Ok(req_fn) =
            js_sys::Reflect::get(&token_client, &JsValue::from_str("requestAccessToken"))
                .and_then(|v| v.dyn_into::<Function>())
        {
            let prompt_opts = js_sys::Object::new();
            let _ = js_sys::Reflect::set(
                &prompt_opts,
                &JsValue::from_str("prompt"),
                &JsValue::from_str(""),
            );
            let _ = req_fn.call1(&token_client, &prompt_opts);
        }
    });
}

pub(crate) async fn try_export_google_drive_file_in_browser(
    source_kind: GmDocumentSource,
    file_id: &str,
    access_token: &str,
) -> Option<String> {
    let export_mime = match source_kind {
        GmDocumentSource::GoogleSheet => "text/csv",
        _ => "text/plain",
    };
    let encoded_id: String = js_sys::encode_uri_component(file_id.trim()).into();
    let url = format!(
        "https://www.googleapis.com/drive/v3/files/{encoded_id}/export?mimeType={export_mime}"
    );
    fetch_text("GET", &url, Some(access_token))
        .await
        .ok()
        .filter(|s| !s.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_google_drive_file_id_from_urls() {
        assert_eq!(
            extract_google_drive_file_id_and_kind("   "),
            (String::new(), None)
        );
        assert_eq!(
            extract_google_drive_file_id_and_kind(
                "https://docs.google.com/document/d/1DocFileId_ABC/edit?usp=sharing"
            ),
            ("1DocFileId_ABC".to_string(), Some("GOOGLE_DOC"))
        );
        assert_eq!(
            extract_google_drive_file_id_and_kind(
                "https://docs.google.com/spreadsheets/d/1SheetFileId_XYZ/edit#gid=0"
            ),
            ("1SheetFileId_XYZ".to_string(), Some("GOOGLE_SHEET"))
        );
        assert_eq!(
            extract_google_drive_file_id_and_kind(
                "https://drive.google.com/open?id=1OpenId_99&foo=1"
            ),
            ("1OpenId_99".to_string(), None)
        );
        assert_eq!(
            extract_google_drive_file_id_and_kind("raw_file_id_42"),
            ("raw_file_id_42".to_string(), None)
        );
    }
}
