//! Canonical 24-chapter Satya TTRPG Rules Book catalog, Markdown rendering, IC/OOC channel parsing, and search.

use pyo3::prelude::*;
use satya_py_bridge::{PyJsonDict, impl_from_fields, to_py_object};
use satya_schema::{RulesChapterDocument, RulesChapterSummary, RulesSearchHit};

/// Metadata summary for a canonical chapter in the Satya TTRPG Rules Book.
#[pyclass(name = "RulesChapterSummary", get_all)]
#[derive(Debug, Clone)]
pub struct PyRulesChapterSummary {
    /// Canonical chapter slug identifier.
    pub chapter_id: String,
    /// Book part/section grouping label.
    pub part: String,
    /// Human-readable chapter title.
    pub title: String,
    /// Relative path inside `docs/ttrpg/`.
    pub relative_path: String,
    /// Concise summary of the rules covered in this chapter.
    pub description: String,
    /// Top-level `##` and `###` section headings.
    pub headings: Vec<String>,
}

impl_from_fields!(RulesChapterSummary => PyRulesChapterSummary {
    chapter_id,
    part,
    title,
    relative_path,
    description,
    headings,
});

/// Full Satya TTRPG Rules Book chapter document including Markdown and pre-rendered HTML.
#[pyclass(name = "RulesChapterDocument", get_all)]
#[derive(Debug, Clone)]
pub struct PyRulesChapterDocument {
    /// Canonical chapter slug identifier.
    pub chapter_id: String,
    /// Book part/section grouping label.
    pub part: String,
    /// Human-readable chapter title.
    pub title: String,
    /// Relative path inside `docs/ttrpg/`.
    pub relative_path: String,
    /// Concise summary of the rules covered in this chapter.
    pub description: String,
    /// Top-level `##` and `###` section headings.
    pub headings: Vec<String>,
    /// Raw canonical Markdown source of the chapter.
    pub markdown: String,
    /// Pre-rendered safe HTML representation of the chapter.
    pub rendered_html: String,
}

impl From<RulesChapterDocument> for PyRulesChapterDocument {
    fn from(d: RulesChapterDocument) -> Self {
        Self {
            chapter_id: d.summary.chapter_id,
            part: d.summary.part,
            title: d.summary.title,
            relative_path: d.summary.relative_path,
            description: d.summary.description,
            headings: d.summary.headings,
            markdown: d.markdown,
            rendered_html: d.rendered_html,
        }
    }
}

/// Ranked section match returned when searching across the Satya TTRPG Rules Book.
#[pyclass(name = "RulesSearchHit", get_all)]
#[derive(Debug, Clone)]
pub struct PyRulesSearchHit {
    /// Canonical chapter slug identifier where the match occurred.
    pub chapter_id: String,
    /// Human-readable title of the matching chapter.
    pub chapter_title: String,
    /// Relative file path inside `docs/ttrpg/`.
    pub relative_path: String,
    /// Heading of the specific section that matched the query.
    pub section_heading: String,
    /// Markdown excerpt of the matching section.
    pub snippet: String,
    /// Relevance score computed from keyword and heading hits.
    pub score: usize,
}

impl_from_fields!(RulesSearchHit => PyRulesSearchHit {
    chapter_id,
    chapter_title,
    relative_path,
    section_heading,
    snippet,
    score,
});

/// Returns the ordered list of chapter metadata summaries in the Satya TTRPG Rules Book (`docs/ttrpg/`).
#[pyfunction]
pub fn list_rules_chapters() -> Vec<PyRulesChapterSummary> {
    satya_rules_book::list_rules_chapters()
        .into_iter()
        .map(PyRulesChapterSummary::from)
        .collect()
}

/// Looks up a single chapter in the Satya TTRPG Rules Book by its `chapter_id` slug.
#[pyfunction]
pub fn get_rules_chapter(chapter_id: &str) -> Option<PyRulesChapterDocument> {
    satya_rules_book::get_rules_chapter(chapter_id).map(PyRulesChapterDocument::from)
}

/// Searches across all chapters of the Satya TTRPG Rules Book (`docs/ttrpg/`) and returns ranked section hits.
#[pyfunction]
#[pyo3(signature = (query, max_results=5))]
pub fn search_rules_book(query: &str, max_results: usize) -> Vec<PyRulesSearchHit> {
    satya_rules_book::search_rules_book(query, max_results)
        .into_iter()
        .map(PyRulesSearchHit::from)
        .collect()
}

/// Renders a Satya TTRPG Markdown string into safe HTML.
#[pyfunction]
pub fn render_rules_markdown_to_html(markdown: &str) -> String {
    satya_rules_book::render_rules_markdown_to_html(markdown)
}

/// Extracts `##` and `###` section headings from Markdown while skipping fenced code blocks.
#[pyfunction]
pub fn extract_markdown_headings(markdown: &str) -> Vec<String> {
    satya_rules_book::extract_markdown_headings(markdown)
}

/// Splits embedded `> [!OOC]` / ```` ```ooc ```` and `> [!IC]` / ```` ```ic ```` blocks from outer chat text.
#[pyfunction]
#[pyo3(signature = (markdown, channel_context="IN_CHARACTER"))]
pub fn parse_chat_channel_segments(
    py: Python<'_>,
    markdown: &str,
    channel_context: &str,
) -> PyResult<PyJsonDict> {
    to_py_object(
        py,
        &satya_rules_book::parse_chat_channel_segments(markdown, channel_context),
    )
}

/// PyO3 native extension module (`satya_py._rules_book`).
#[pymodule(name = "_rules_book")]
pub fn _rules_book(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyRulesChapterSummary>()?;
    m.add_class::<PyRulesChapterDocument>()?;
    m.add_class::<PyRulesSearchHit>()?;
    m.add_function(wrap_pyfunction!(list_rules_chapters, m)?)?;
    m.add_function(wrap_pyfunction!(get_rules_chapter, m)?)?;
    m.add_function(wrap_pyfunction!(search_rules_book, m)?)?;
    m.add_function(wrap_pyfunction!(render_rules_markdown_to_html, m)?)?;
    m.add_function(wrap_pyfunction!(extract_markdown_headings, m)?)?;
    m.add_function(wrap_pyfunction!(parse_chat_channel_segments, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rules_book_py_roundtrip() {
        let chapters = list_rules_chapters();
        assert_eq!(chapters.len(), 24);
        let hits = search_rules_book("Tactical Triad", 3);
        assert!(!hits.is_empty());
        let segs = satya_rules_book::parse_chat_channel_segments(
            "I step forward.\n> [!OOC] What TN is this?",
            "IN_CHARACTER",
        );
        assert!(segs.has_embedded_ooc);
        assert_eq!(segs.ic_text, "I step forward.");
        assert_eq!(segs.ooc_text, "What TN is this?");
    }
}
