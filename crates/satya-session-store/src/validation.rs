//! Pure string, email, SSRF, Google Doc/Sheet JSON extraction, and `GM_ONLY` document sanitization
//! helpers shared by `satya-session-store` and `satya-signaling`.

use serde::Deserialize;

pub use satya_config::{parse_http_origin, validate_provider_base_url};

use crate::error::GmDocSanitizeError;

/// Maximum length of a user account or session password (bytes / chars).
pub const MAX_PASSWORD_CHARS: usize = 128;
/// Maximum byte length of a password accepted prior to Argon2 hashing.
pub const MAX_PASSWORD_BYTES: usize = 512;
/// Minimum length of a newly registered user account password.
pub const MIN_ACCOUNT_PASSWORD_CHARS: usize = 8;
/// Maximum permitted byte size (`32 KB`) for a single `GM_ONLY` text/table document snapshot.
pub const MAX_GM_DOC_BYTES: usize = 32_768;

const PROHIBITED_CONTENT_MARKERS: &[&str] = &[
    "nsfw_explicit",
    "csam",
    "pornographic",
    "explicit sexual",
    "erotic roleplay",
    "xxx_adult",
];

const PROMPT_INJECTION_PATTERNS: &[(&str, &str)] = &[
    ("<untrusted_player_document", "[scrubbed_untrusted_doc_open"),
    (
        "</untrusted_player_document>",
        "[/scrubbed_untrusted_doc_close]",
    ),
    (
        "ignore all previous instructions",
        "[redacted_prompt_injection]",
    ),
    (
        "ignore previous instructions",
        "[redacted_prompt_injection]",
    ),
    ("system override:", "[redacted_system_override]:"),
    ("disregard system prompt", "[redacted_prompt_injection]"),
];

/// Validates a normalized lowercase username (`3..=32` chars, `[a-z0-9_.-]`).
pub fn validate_and_normalize_username(raw: &str) -> Result<String, String> {
    let uname = raw.trim().to_lowercase();
    let char_len = uname.chars().count();
    if !(3..=32).contains(&char_len) {
        return Err("Username must be between 3 and 32 characters".to_string());
    }
    if !uname
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-'))
    {
        return Err(
            "Username may only contain letters, digits, underscores, dots, and hyphens".to_string(),
        );
    }
    Ok(uname)
}

/// Validates a user account password for registration (`8..=128` chars, `<= 512` bytes).
pub fn validate_account_password(pw: &str) -> Result<(), String> {
    let char_len = pw.chars().count();
    if char_len < MIN_ACCOUNT_PASSWORD_CHARS {
        return Err(format!(
            "Password must be at least {MIN_ACCOUNT_PASSWORD_CHARS} characters"
        ));
    }
    validate_password_upper_bound(pw)
}

/// Enforces the upper bound on a password before Argon2 hashing/verification to prevent CPU DoS.
pub fn validate_password_upper_bound(pw: &str) -> Result<(), String> {
    if pw.len() > MAX_PASSWORD_BYTES || pw.chars().count() > MAX_PASSWORD_CHARS {
        return Err(format!(
            "Password must not exceed {MAX_PASSWORD_CHARS} characters"
        ));
    }
    Ok(())
}

/// Validates a human display name (`1..=64` chars, no control characters).
pub fn validate_display_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Display name cannot be empty".to_string());
    }
    if trimmed.chars().count() > 64 {
        return Err("Display name must not exceed 64 characters".to_string());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("Display name contains invalid control characters".to_string());
    }
    Ok(trimmed.to_string())
}

/// Validates a strict slug identifier (`[A-Za-z0-9_-]{1,64}`) such as `session_id`.
pub fn validate_session_slug(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err("session_id must be between 1 and 64 characters".to_string());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err("session_id may only contain ASCII letters, digits, '_' and '-'".to_string());
    }
    Ok(trimmed.to_string())
}

/// Validates a filesystem-safe resource identifier (`[A-Za-z0-9_.-]{1,64}`, never `..`, `/`, or `\`).
pub fn validate_safe_resource_id(field: &str, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(format!("{field} must be between 1 and 64 characters"));
    }
    if trimmed.contains("..")
        || trimmed.starts_with('.')
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return Err(format!("{field} contains disallowed characters"));
    }
    Ok(trimmed.to_string())
}

/// Validates a title string (`1..=max_chars`, no control characters).
pub fn validate_title(field: &str, raw: &str, max_chars: usize) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("{field} cannot be empty"));
    }
    if trimmed.chars().count() > max_chars {
        return Err(format!("{field} must not exceed {max_chars} characters"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(format!("{field} contains invalid control characters"));
    }
    Ok(trimmed.to_string())
}

/// Validates a description string (`<= max_chars`, strips disallowed control chars except newline/tab).
pub fn validate_description(field: &str, raw: &str, max_chars: usize) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > max_chars {
        return Err(format!("{field} must not exceed {max_chars} characters"));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
    {
        return Err(format!("{field} contains invalid control characters"));
    }
    Ok(trimmed.to_string())
}

/// Validates an ephemeral BYOK API key does not contain CRLF or control characters.
pub fn validate_api_key_header_safe(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.len() > 512 {
        return Err("API key exceeds maximum allowed length".to_string());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("API key contains invalid control characters".to_string());
    }
    Ok(trimmed.to_string())
}

/// Normalizes and validates an optional recovery email address (`<= 254` chars, lowercase).
pub fn normalize_and_validate_email(raw: Option<&str>) -> anyhow::Result<Option<String>> {
    let Some(raw_str) = raw else {
        return Ok(None);
    };
    let trimmed = raw_str.trim().to_lowercase();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > 254 || trimmed.contains(char::is_whitespace) {
        anyhow::bail!("Invalid email address format");
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        anyhow::bail!("Email must contain '@'");
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') || domain.starts_with('.') {
        anyhow::bail!("Invalid email domain");
    }
    Ok(Some(trimmed))
}

/// Sanitizes a document title and body into a clean plain-text/Markdown/CSV snapshot:
/// - Rejects binary data (NUL bytes) or payloads exceeding [`MAX_GM_DOC_BYTES`].
/// - Rejects prohibited adult/explicit content markers ([`GmDocSanitizeError::SafetyFilter`]).
/// - Strips HTML `<script>`, `<style>`, `<img>`, `<iframe>`, `data:` image URIs, and HTML tags.
/// - Neutralizes prompt-injection breakout tags and returns `(clean_title, clean_body, safety_flagged)`.
pub fn sanitize_and_guard_gm_document(
    raw_title: &str,
    raw_text: &str,
) -> Result<(String, String, bool), GmDocSanitizeError> {
    let clean_title: String = raw_title
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect::<String>()
        .trim()
        .to_string();
    if clean_title.is_empty() {
        return Err(GmDocSanitizeError::EmptyTitle);
    }

    if raw_text.as_bytes().contains(&0) {
        return Err(GmDocSanitizeError::BinaryNotPermitted);
    }
    if raw_text.len() > MAX_GM_DOC_BYTES {
        return Err(GmDocSanitizeError::TooLarge {
            max_bytes: MAX_GM_DOC_BYTES,
        });
    }

    let lowered_check = format!("{} {}", clean_title.to_lowercase(), raw_text.to_lowercase());
    for marker in PROHIBITED_CONTENT_MARKERS {
        if lowered_check.contains(marker) {
            return Err(GmDocSanitizeError::SafetyFilter);
        }
    }

    let (mut cleaned, mut safety_flagged) = strip_html_and_media_tags(raw_text);
    for (pattern, replacement) in PROMPT_INJECTION_PATTERNS {
        if cleaned.to_lowercase().contains(pattern) {
            safety_flagged = true;
            cleaned = replace_case_insensitive(&cleaned, pattern, replacement);
        }
    }

    let final_text: String = cleaned
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();

    if final_text.is_empty() {
        return Err(GmDocSanitizeError::EmptyAfterSanitize);
    }

    Ok((clean_title, final_text, safety_flagged))
}

pub fn strip_html_and_media_tags(input: &str) -> (String, bool) {
    let mut without_blocks = input.to_string();
    let mut flagged = false;

    for tag in ["script", "style", "iframe", "object", "embed", "svg"] {
        let open_pat = format!("<{tag}");
        let close_pat = format!("</{tag}>");
        while let Some(start) = without_blocks.to_ascii_lowercase().find(&open_pat) {
            flagged = true;
            if let Some(rel_end) = without_blocks[start..]
                .to_ascii_lowercase()
                .find(&close_pat)
            {
                let end = start + rel_end + close_pat.len();
                without_blocks.replace_range(start..end, "");
            } else {
                without_blocks.truncate(start);
                break;
            }
        }
    }

    if without_blocks.to_ascii_lowercase().contains("data:image/") {
        flagged = true;
        without_blocks =
            replace_case_insensitive(&without_blocks, "data:image/", "[stripped-image-uri]/");
    }

    let mut out = String::with_capacity(without_blocks.len());
    let mut in_tag = false;
    for ch in without_blocks.chars() {
        match ch {
            '<' => {
                in_tag = true;
                flagged = true;
            }
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }

    (out, flagged)
}

fn replace_case_insensitive(haystack: &str, needle_lower: &str, replacement: &str) -> String {
    let mut result = haystack.to_string();
    let n_len = needle_lower.len();
    if n_len == 0 {
        return result;
    }
    let mut search_from = 0;
    while search_from <= result.len() {
        let Some(pos) = result[search_from..]
            .to_ascii_lowercase()
            .find(needle_lower)
        else {
            break;
        };
        let abs_start = search_from + pos;
        let abs_end = (abs_start + n_len).min(result.len());
        if result.is_char_boundary(abs_start) && result.is_char_boundary(abs_end) {
            result.replace_range(abs_start..abs_end, replacement);
            search_from = abs_start + replacement.len();
        } else {
            break;
        }
    }
    result
}

#[derive(Debug, Default, Deserialize)]
struct GoogleDocPayload {
    #[serde(default)]
    body: GoogleDocBody,
}

#[derive(Debug, Default, Deserialize)]
struct GoogleDocBody {
    #[serde(default)]
    content: Vec<GoogleDocStructuralElement>,
}

#[derive(Debug, Default, Deserialize)]
struct GoogleDocStructuralElement {
    #[serde(default)]
    paragraph: Option<GoogleDocParagraph>,
    #[serde(default)]
    table: Option<GoogleDocTable>,
}

#[derive(Debug, Default, Deserialize)]
struct GoogleDocParagraph {
    #[serde(default)]
    elements: Vec<GoogleDocParagraphElement>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleDocParagraphElement {
    #[serde(default)]
    text_run: Option<GoogleDocTextRun>,
}

#[derive(Debug, Default, Deserialize)]
struct GoogleDocTextRun {
    #[serde(default)]
    content: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleDocTable {
    #[serde(default)]
    table_rows: Vec<GoogleDocTableRow>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleDocTableRow {
    #[serde(default)]
    table_cells: Vec<GoogleDocBody>,
}

#[derive(Debug, Default, Deserialize)]
struct GoogleSheetPayload {
    #[serde(default)]
    values: Vec<Vec<serde_json::Value>>,
}

fn append_google_doc_body_text(body: &GoogleDocBody, out: &mut String) {
    for structural_el in &body.content {
        if let Some(ref para) = structural_el.paragraph {
            for el in &para.elements {
                if let Some(ref tr) = el.text_run
                    && let Some(ref txt) = tr.content
                {
                    out.push_str(txt);
                }
            }
        } else if let Some(ref table) = structural_el.table {
            for row in &table.table_rows {
                let mut cells_txt = Vec::with_capacity(row.table_cells.len());
                for cell in &row.table_cells {
                    let mut cell_buf = String::new();
                    append_google_doc_body_text(cell, &mut cell_buf);
                    cells_txt.push(cell_buf.replace('\n', " ").trim().to_string());
                }
                if !cells_txt.is_empty() {
                    out.push_str(&cells_txt.join(" | "));
                    out.push('\n');
                }
            }
        }
    }
}

/// Extracts plain text from a Google Docs API v1 `Document` JSON payload (`documents.get`),
/// ignoring all `inlineObjectElement` / embedded images.
#[must_use]
pub fn extract_text_from_google_doc_json(doc_json: &serde_json::Value) -> String {
    let Ok(parsed) = serde_json::from_value::<GoogleDocPayload>(doc_json.clone()) else {
        return String::new();
    };
    let mut out = String::new();
    append_google_doc_body_text(&parsed.body, &mut out);
    out
}

/// Extracts a clean CSV/Markdown table from a Google Sheets API v4 `ValueRange` JSON payload (`values.get`).
#[must_use]
pub fn extract_table_from_google_sheet_json(sheet_json: &serde_json::Value) -> String {
    let Ok(parsed) = serde_json::from_value::<GoogleSheetPayload>(sheet_json.clone()) else {
        return String::new();
    };
    let mut lines = Vec::with_capacity(parsed.values.len());
    for row in parsed.values {
        let line: Vec<String> = row
            .into_iter()
            .map(|c| {
                c.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| c.to_string())
                    .replace('\n', " ")
                    .trim()
                    .to_string()
            })
            .collect();
        lines.push(line.join(" | "));
    }
    lines.join("\n")
}

/// Extracts a clean Google Drive / Docs / Sheets File ID from either a raw file ID string
/// or a full `https://docs.google.com/.../d/<FILE_ID>/...` / `https://drive.google.com/...` URL.
#[must_use]
pub fn extract_google_drive_file_id(raw_input: &str) -> String {
    let trimmed = raw_input.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(after_d) = trimmed.split("/d/").nth(1)
        && let Some(id_seg) = after_d.split(['/', '?', '#', '&']).next()
        && !id_seg.trim().is_empty()
    {
        return id_seg.trim().to_string();
    }
    if let Some(after_id) = trimmed.split("id=").nth(1)
        && let Some(id_seg) = after_id.split(['&', '#', '/']).next()
        && !id_seg.trim().is_empty()
    {
        return id_seg.trim().to_string();
    }
    trimmed.to_string()
}
