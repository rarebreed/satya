//! Unified filename slugification and local portable bundle disk mirrors
//! (`.satyachar` and `.satyamap`) with test-temp isolation.

use std::path::PathBuf;

/// Styles for [`slugify`] formatting across portable filenames (`_`) and URL slugs (`-`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlugSeparator {
    /// Lowercase ASCII separated by `_` (used for `.satyachar` / `.satyamap` filenames).
    Underscore,
    /// Lowercase ASCII separated by `-` (used for campaign and session URL slugs).
    Hyphen,
}

/// Converts `raw` into a bounded, ASCII-safe slug, returning `fallback` when no alphanumeric
/// characters remain.
#[must_use]
pub fn slugify(raw: &str, sep: SlugSeparator, max_chars: usize, fallback: &str) -> String {
    let sep_ch = match sep {
        SlugSeparator::Underscore => '_',
        SlugSeparator::Hyphen => '-',
    };
    let mut slug = String::new();
    match sep {
        SlugSeparator::Underscore => {
            for ch in raw.chars() {
                if ch.is_ascii_alphanumeric() {
                    slug.push(ch.to_ascii_lowercase());
                } else {
                    slug.push(sep_ch);
                }
            }
            let trimmed = slug.trim_matches(sep_ch);
            if trimmed.is_empty() {
                fallback.to_string()
            } else {
                trimmed.chars().take(max_chars).collect()
            }
        }
        SlugSeparator::Hyphen => {
            let mut prev_sep = false;
            for ch in raw.trim().to_lowercase().chars() {
                if ch.is_ascii_alphanumeric() {
                    slug.push(ch);
                    prev_sep = false;
                } else if !prev_sep && !slug.is_empty() {
                    slug.push(sep_ch);
                    prev_sep = true;
                }
                if slug.len() >= max_chars {
                    break;
                }
            }
            let trimmed = slug.trim_matches(sep_ch);
            if trimmed.is_empty() {
                fallback.to_string()
            } else {
                trimmed.to_string()
            }
        }
    }
}

/// Kind of portable user bundle mirrored to local disk (`~/Satya/...`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalBundleKind {
    /// Binary `.satyachar` character sheet bundle (`~/Satya/characters/*.satyachar`).
    Character,
    /// Pretty JSON `.satyamap` battlemap bundle (`~/Satya/maps/*.satyamap`).
    Map,
}

impl LocalBundleKind {
    fn extension(self) -> &'static str {
        match self {
            Self::Character => "satyachar",
            Self::Map => "satyamap",
        }
    }

    fn strip_prefixes(self, raw_id: &str) -> &str {
        match self {
            Self::Character => raw_id.trim_start_matches("char_"),
            Self::Map => raw_id
                .trim_start_matches("map_")
                .trim_start_matches("map-"),
        }
    }

    fn slug_fallback(self) -> &'static str {
        match self {
            Self::Character => "operator",
            Self::Map => "battlemap",
        }
    }

    fn max_slug_chars(self) -> usize {
        match self {
            Self::Character => 36,
            Self::Map => 40,
        }
    }

    /// Resolves the destination directory for local bundle mirrors, honoring env overrides
    /// and isolating test runs inside `std::env::temp_dir()`.
    #[must_use]
    pub fn resolve_dir(self) -> PathBuf {
        let env_var = match self {
            Self::Character => "SATYA_LOCAL_CHARACTERS_DIR",
            Self::Map => "SATYA_LOCAL_MAPS_DIR",
        };
        if let Ok(custom) = std::env::var(env_var)
            && !custom.trim().is_empty()
        {
            return PathBuf::from(custom.trim());
        }
        #[cfg(test)]
        {
            let sub = match self {
                Self::Character => "satya_test_characters",
                Self::Map => "satya_test_maps",
            };
            std::env::temp_dir().join(sub)
        }
        #[cfg(not(test))]
        {
            match self {
                Self::Character => satya_storage::default_local_satya_characters_dir(),
                Self::Map => satya_storage::default_local_satya_maps_dir(),
            }
        }
    }
}

/// Writes `bytes` to the test-safe local mirror directory for `kind`, returning the written [`PathBuf`].
pub fn write_local_bundle(
    kind: LocalBundleKind,
    title: &str,
    resource_id: &str,
    bytes: &[u8],
) -> std::io::Result<PathBuf> {
    let dir = kind.resolve_dir();
    std::fs::create_dir_all(&dir)?;
    let slug = slugify(
        title,
        SlugSeparator::Underscore,
        kind.max_slug_chars(),
        kind.slug_fallback(),
    );
    let raw_short: String = kind
        .strip_prefixes(resource_id)
        .chars()
        .take(8)
        .collect();
    let short_id: String = raw_short
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .collect();
    let ext = kind.extension();
    let filename = if short_id.is_empty() {
        format!("{slug}.{ext}")
    } else {
        format!("{slug}_{short_id}.{ext}")
    };
    let path = dir.join(filename);
    std::fs::write(&path, bytes)?;
    Ok(path)
}
