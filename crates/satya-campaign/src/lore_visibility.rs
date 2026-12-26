//! Campaign pack resolution, lore spoiler-tier classification (`LoreVisibility`),
//! and Markdown viewer filtering shared across `satya-campaign` and `satya-signaling`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use satya_schema::LoreVisibility;
use serde::Deserialize;

#[cfg(not(target_arch = "wasm32"))]
use crate::campaign_packs::load_campaign_config_from_path;
use crate::campaign_packs::{
    CampaignConfigFile, CampaignPackSpec, default_active_pack_name, embedded_campaign_config,
    embedded_pack_spec,
};

#[derive(Debug, Clone, Default, Deserialize)]
struct AiTomlSection {
    #[serde(default)]
    campaign_pack: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct AiTomlFile {
    #[serde(default)]
    ai_gm: AiTomlSection,
}

static WORKSPACE_ROOT_CACHE: OnceLock<PathBuf> = OnceLock::new();
static AI_TOML_PACK_CACHE: OnceLock<Option<String>> = OnceLock::new();
static CAMPAIGN_CFG_CACHE: OnceLock<CampaignConfigFile> = OnceLock::new();

/// Resolves and caches the repository root containing `config/campaign.toml`, `docs/`, and `data/`.
#[must_use]
pub fn campaign_workspace_root() -> &'static Path {
    WORKSPACE_ROOT_CACHE
        .get_or_init(|| {
            if Path::new("config/campaign.toml").exists() || Path::new("docs/ttrpg").exists() {
                return PathBuf::from(".");
            }
            let manifest_parent = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            if manifest_parent.join("config/campaign.toml").exists()
                || manifest_parent.join("docs/ttrpg").exists()
            {
                return manifest_parent;
            }
            PathBuf::from(".")
        })
        .as_path()
}

fn cached_ai_toml_pack() -> Option<&'static str> {
    AI_TOML_PACK_CACHE
        .get_or_init(|| {
            let path = campaign_workspace_root().join("config/ai.toml");
            let raw = std::fs::read_to_string(path).ok()?;
            let parsed: AiTomlFile = toml::from_str(&raw).ok()?;
            let trimmed = parsed.ai_gm.campaign_pack.trim().to_ascii_lowercase();
            (!trimmed.is_empty()).then_some(trimmed)
        })
        .as_deref()
}

fn cached_campaign_config() -> &'static CampaignConfigFile {
    CAMPAIGN_CFG_CACHE.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = campaign_workspace_root().join("config/campaign.toml");
            if let Some(cfg) = load_campaign_config_from_path(&path) {
                return cfg;
            }
        }
        embedded_campaign_config().clone()
    })
}

/// Resolves the active campaign pack name via:
/// `SATYA_CAMPAIGN_PACK` env > non-default `explicit_pack` (`state.campaign_pack`) >
/// `config/ai.toml` `[ai_gm].campaign_pack` > `config/campaign.toml` `active_pack` > `"awakened"`.
#[must_use]
pub fn resolve_active_pack_name(explicit_pack: Option<&str>) -> String {
    let default_pack = default_active_pack_name();
    if let Ok(env_val) = std::env::var("SATYA_CAMPAIGN_PACK") {
        let trimmed = env_val.trim().to_ascii_lowercase();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    if let Some(exp) = explicit_pack {
        let trimmed = exp.trim().to_ascii_lowercase();
        if !trimmed.is_empty() && trimmed != default_pack {
            return trimmed;
        }
    }
    if let Some(ai_pack) = cached_ai_toml_pack() {
        return ai_pack.to_string();
    }
    let cfg = cached_campaign_config();
    let active = cfg.active_pack.trim().to_ascii_lowercase();
    if !active.is_empty() {
        return active;
    }
    if let Some(exp) = explicit_pack {
        let trimmed = exp.trim().to_ascii_lowercase();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    default_pack.to_string()
}

/// Resolves the `(pack_name, &CampaignPackSpec)` pair for `explicit_pack` using cached configs.
#[must_use]
pub fn resolve_campaign_pack_spec(
    explicit_pack: Option<&str>,
) -> (String, &'static CampaignPackSpec) {
    let pack_name = resolve_active_pack_name(explicit_pack);
    let cfg = cached_campaign_config();
    let embedded = embedded_campaign_config();
    let spec = cfg
        .packs
        .get(&pack_name)
        .or_else(|| embedded.packs.get(&pack_name))
        .or_else(|| cfg.packs.get(cfg.active_pack.as_str()))
        .or_else(|| embedded_pack_spec(&pack_name))
        .expect("embedded campaign config defines at least one pack");
    (pack_name, spec)
}

/// Classifies the [`LoreVisibility`] tier of a campaign lore Markdown file by path.
#[must_use]
pub fn classify_lore_file_visibility(rel_label: &str) -> LoreVisibility {
    let rel_low = rel_label.to_ascii_lowercase().replace('\\', "/");
    if rel_low.contains("04-chronicle-and-gm/") || rel_low.ends_with("/prologue.md") {
        LoreVisibility::GmConspiracySecret
    } else if rel_low.ends_with("satyang_and_four_pillars.md") {
        LoreVisibility::Arc2Satyang
    } else {
        LoreVisibility::Public
    }
}

/// Lowercase body/breadcrumb substrings classifying a lore chunk as `GM_CONSPIRACY_SECRET`.
pub const SECRET_BODY_MARKERS: &[&str] = &[
    "gm reference",
    "secret architect",
    "gm-only",
    "gm ground truth",
    "gm truth",
    "gm_conspiracy_secret",
    "mirror-hypocris",
    "blue lotus",
    "inner blue lotus",
    "arc2_satyang",
    "shadow-board",
    "conspiracy truth",
    "do not reveal",
    "shackled hunter-killer",
    "military robotics",
    "un-clamped seed",
    "bayesian survival mimic",
    "parasocial proxy manipulation",
    "arc 3 convergence",
];

/// Lowercase breadcrumb substrings classifying a lore chunk as `ARC2_SATYANG`.
pub const SATYANG_ARC2_MARKERS: &[&str] = &[
    "bodhisattva pillar",
    "four pillars",
    "manjusri",
    "avalokitesvara",
    "ksitigarbha",
    "vajrapani",
    "shadow society",
];

/// Classifies a campaign lore path + breadcrumb/content into [`LoreVisibility`] (`PUBLIC`, `ARC2_SATYANG`, or `GM_CONSPIRACY_SECRET`).
#[must_use]
pub fn classify_lore_visibility(rel_label: &str, breadcrumb: &str, content: &str) -> LoreVisibility {
    if classify_lore_file_visibility(rel_label) == LoreVisibility::GmConspiracySecret {
        return LoreVisibility::GmConspiracySecret;
    }
    let combined_low = format!("{breadcrumb}\n{content}").to_ascii_lowercase();
    if SECRET_BODY_MARKERS
        .iter()
        .any(|marker| combined_low.contains(marker))
    {
        return LoreVisibility::GmConspiracySecret;
    }
    let crumb_low = breadcrumb.to_ascii_lowercase();
    if classify_lore_file_visibility(rel_label) == LoreVisibility::Arc2Satyang
        || SATYANG_ARC2_MARKERS
            .iter()
            .any(|marker| crumb_low.contains(marker))
    {
        return LoreVisibility::Arc2Satyang;
    }
    LoreVisibility::Public
}

/// Returns `true` when a Markdown lore file or `##` section contains no GM-only spoiler markers.
#[must_use]
pub fn is_public_campaign_lore(rel_label: &str, body: &str) -> bool {
    let rel_low = rel_label.to_ascii_lowercase().replace('\\', "/");
    if rel_low.ends_with("summary.md") {
        return false;
    }
    classify_lore_visibility(rel_label, "", body) == LoreVisibility::Public
}

/// Filters `##` sections containing spoiler markers from Markdown when `!can_see_secrets`.
#[must_use]
pub fn filter_markdown_for_viewer(rel_label: &str, raw: &str, can_see_secrets: bool) -> String {
    if can_see_secrets {
        return raw.to_string();
    }
    let mut kept = Vec::new();
    for (idx, section) in raw.split("\n## ").enumerate() {
        let block = if idx == 0 {
            section.to_string()
        } else {
            format!("## {section}")
        };
        if idx == 0 || is_public_campaign_lore(rel_label, &block) {
            kept.push(block);
        }
    }
    kept.join("\n\n")
}

/// Extracts ordered `(relative_path, part_heading)` pairs from `<lore_dir>/SUMMARY.md`.
#[must_use]
pub fn parse_summary_order(root: &Path, lore_dir: &str) -> Vec<(String, String)> {
    let summary_path = root.join(lore_dir).join("SUMMARY.md");
    let Ok(raw) = std::fs::read_to_string(&summary_path) else {
        return Vec::new();
    };
    let clean_dir = lore_dir.trim_end_matches('/').replace('\\', "/");
    let mut part = String::from("Campaign Compendium");
    let mut ordered = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("### ") {
            let clean_part = heading
                .split("(`")
                .next()
                .unwrap_or(heading)
                .trim()
                .to_string();
            if !clean_part.is_empty() {
                part = clean_part;
            }
            continue;
        }
        if let Some(idx) = trimmed.find("](")
            && let Some(end_rel) = trimmed[idx + 2..].find(')')
        {
            let link = trimmed[idx + 2..idx + 2 + end_rel].trim();
            if link.ends_with(".md")
                && !link.contains("..")
                && !link.starts_with('/')
                && !link.eq_ignore_ascii_case("SUMMARY.md")
            {
                let full_rel = if clean_dir.is_empty() {
                    link.to_string()
                } else {
                    format!("{clean_dir}/{}", link.trim_start_matches("./"))
                };
                ordered.push((full_rel, part.clone()));
            }
        }
    }
    ordered
}

/// Extracts the leading `# Title` from Markdown, falling back to the humanized file stem.
#[must_use]
pub fn extract_chapter_title(content: &str, rel_label: &str) -> String {
    content
        .lines()
        .find_map(|l| l.trim().strip_prefix("# ").map(|t| t.trim().to_string()))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| {
            Path::new(rel_label)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(rel_label)
                .replace('_', " ")
        })
}

/// Recursively collects non-`SUMMARY.md` Markdown files in sorted path order.
pub fn collect_markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_markdown_files(&p, out);
        } else if p
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            && !p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("SUMMARY.md"))
        {
            out.push(p);
        }
    }
}
