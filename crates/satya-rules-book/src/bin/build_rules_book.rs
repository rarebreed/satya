//! CLI utility (`cargo run -p satya-rules-book --features book-builder --bin build-rules-book`)
//! that compiles all 24 canonical chapters of the Satya TTRPG Rules Book (`docs/ttrpg/`) into
//! static HTML pages and `catalog.json` inside `docs/book/`.

use satya_engine_core::{
    CarryMode, CascadeRollConfig, compute_stats, paired_list_signed_margin_pmfs,
};
use satya_rules_book::{canonical_rules_chapters, escape_html_text, render_rules_markdown_to_html};
use serde_json::json;
use std::fs;
use std::path::Path;

const SATYA_BOOK_CSS: &str = include_str!("../../assets/rules_book/satya_book.css");
const SATYA_BOOK_JS: &str = include_str!("../../assets/rules_book/satya_book.js");
const INTERACTIVE_WIDGET_HTML: &str =
    include_str!("../../assets/rules_book/interactive_widget.html");

fn rewrite_chapter_links(rendered_html: &str) -> String {
    let mut out = rendered_html.to_string();
    let mut replace_pair = |src: &str, dst: &str| {
        out = out.replace(&format!("href=\"{src}\""), &format!("href=\"{dst}\""));
        out = out.replace(&format!("href=\"{src}#"), &format!("href=\"{dst}#"));
    };
    for ch in satya_rules_book::list_rules_chapters() {
        let dst = format!("{}.html", ch.chapter_id);
        replace_pair(&ch.relative_path, &dst);
        replace_pair(&format!("../{}", ch.relative_path), &dst);
        if let Some((_, file_name)) = ch.relative_path.rsplit_once('/') {
            replace_pair(file_name, &dst);
        }
    }
    for (src, dst) in [
        (
            "06-health-and-survival/movement_vehicles_and_environment.md",
            "movement_and_vehicles.html",
        ),
        (
            "../06-health-and-survival/movement_vehicles_and_environment.md",
            "movement_and_vehicles.html",
        ),
        (
            "movement_vehicles_and_environment.md",
            "movement_and_vehicles.html",
        ),
    ] {
        replace_pair(src, dst);
    }
    for (src, dst) in [
        ("README.md", "index.html"),
        (
            "01-lifepath-session-zero.md",
            "01_lifepath_session_zero.html",
        ),
        (
            "02-cascading-dice-and-tasks.md",
            "02_cascading_dice_and_tasks.html",
        ),
        (
            "03-ooda-clock-and-stealth.md",
            "03_ooda_clock_and_stealth.html",
        ),
        (
            "04-psyche-morale-and-social-combat.md",
            "04_psyche_morale_and_social_combat.html",
        ),
        (
            "05-melee-and-tactical-triad.md",
            "05_melee_and_tactical_triad.html",
        ),
        (
            "06-firefights-trauma-and-survival.md",
            "06_firefights_trauma_and_survival.html",
        ),
        (
            "07-tradecraft-contacts-cover-and-investigation.md",
            "07_tradecraft_contacts_cover_and_investigation.html",
        ),
        (
            "08-engineering-workshops-and-custom-gear.md",
            "08_engineering_workshops_and_custom_gear.html",
        ),
        (
            "09-electronic-warfare-and-surveillance.md",
            "09_electronic_warfare_and_surveillance.html",
        ),
    ] {
        for prefix in ["../../ttrpg-examples/", "../ttrpg-examples/"] {
            out = out
                .replace(
                    &format!("href=\"{prefix}{src}\""),
                    &format!("href=\"../ttrpg-examples-book/{dst}\""),
                )
                .replace(
                    &format!("href=\"{prefix}{src}#"),
                    &format!("href=\"../ttrpg-examples-book/{dst}#"),
                );
        }
    }
    out.replace("href=\"../../ttrpg-examples/", "href=\"../ttrpg-examples/")
        .replace(
            "href=\"../../campaign/06-essays-and-comparisons/rpg_system_and_setting_comparisons.md",
            "href=\"../campaign-book/rpg_system_and_setting_comparisons.html",
        )
        .replace(
            "href=\"../campaign/06-essays-and-comparisons/rpg_system_and_setting_comparisons.md",
            "href=\"../campaign-book/rpg_system_and_setting_comparisons.html",
        )
        .replace(
            "href=\"../../campaign/03-minds-and-factions/factions_of_2035.md",
            "href=\"../campaign-book/factions_of_2035.html",
        )
        .replace(
            "href=\"../campaign/03-minds-and-factions/factions_of_2035.md",
            "href=\"../campaign-book/factions_of_2035.html",
        )
        .replace(
            "href=\"../../campaign/SUMMARY.md",
            "href=\"../campaign-book/index.html",
        )
        .replace(
            "href=\"../campaign/SUMMARY.md",
            "href=\"../campaign-book/index.html",
        )
        .replace("href=\"../../campaign/", "href=\"../campaign/")
        .replace("src=\"/docs-assets/", "src=\"../assets/")
        .replace("src=\"../../assets/", "src=\"../assets/")
}

fn part_index_from_label(part: &str) -> u8 {
    if part.starts_with("Part VII") {
        7
    } else if part.starts_with("Part VI") {
        6
    } else if part.starts_with("Part V") {
        5
    } else if part.starts_with("Part IV") {
        4
    } else if part.starts_with("Part III") {
        3
    } else if part.starts_with("Part II") {
        2
    } else {
        1
    }
}

fn wrap_book_page_html(
    title: &str,
    active_chapter_id: &str,
    body_html: &str,
    chapters: &[satya_schema::RulesChapterDocument],
    prev_idx: Option<usize>,
    next_idx: Option<usize>,
) -> String {
    let mut nav_items = String::new();
    let idx_cls = if active_chapter_id == "index" {
        "book-nav-link active"
    } else {
        "book-nav-link"
    };
    nav_items.push_str(&format!(
        "<a href=\"index.html\" class=\"{idx_cls}\">0. Table of Contents &amp; Interactive Sandbox</a>"
    ));

    let mut current_part = String::new();
    for (i, doc) in chapters.iter().enumerate() {
        if doc.summary.part != current_part {
            current_part = doc.summary.part.clone();
            nav_items.push_str(&format!(
                "<div class=\"book-nav-part\">{}</div>",
                escape_html_text(&current_part)
            ));
        }
        let cls = if doc.summary.chapter_id == active_chapter_id {
            "book-nav-link active"
        } else {
            "book-nav-link"
        };
        nav_items.push_str(&format!(
            "<a href=\"{}.html\" class=\"{cls}\">{}. {}</a>",
            doc.summary.chapter_id,
            i + 1,
            escape_html_text(&doc.summary.title)
        ));
    }

    let mut footer_links = String::new();
    if let Some(pi) = prev_idx {
        let p = &chapters[pi].summary;
        footer_links.push_str(&format!(
            "<a class=\"book-pager-btn\" href=\"{}.html\">&larr; Previous: {}</a>",
            p.chapter_id,
            escape_html_text(&p.title)
        ));
    } else {
        footer_links.push_str(
            "<a class=\"book-pager-btn\" href=\"index.html\">&larr; Table of Contents</a>",
        );
    }
    if let Some(ni) = next_idx {
        let n = &chapters[ni].summary;
        footer_links.push_str(&format!(
            "<a class=\"book-pager-btn\" href=\"{}.html\">Next: {} &rarr;</a>",
            n.chapter_id,
            escape_html_text(&n.title)
        ));
    }

    let (chapter_num, part_label) = chapters
        .iter()
        .enumerate()
        .find(|(_, d)| d.summary.chapter_id == active_chapter_id)
        .map(|(i, d)| (i + 1, d.summary.part.as_str()))
        .unwrap_or((0, "Part I-VII: Reference & Sandbox"));
    let part_index = part_index_from_label(part_label);
    let part_short = part_label.split(':').next().unwrap_or(part_label).trim();
    let esc_title = escape_html_text(title);
    let esc_part = escape_html_text(part_label);
    let esc_part_short = escape_html_text(part_short);
    let esc_cid = escape_html_text(active_chapter_id);

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <meta name="viewport" content="width=device-width, initial-scale=1"/>
  <title>{esc_title} — Satya TTRPG Rules Book</title>
  <link rel="stylesheet" href="satya_book.css"/>
  <script defer src="satya_book.js"></script>
</head>
<body
  data-book-theme="sangha-robes"
  data-book-view="spread"
  data-part-index="{part_index}"
  data-part-label="{esc_part}"
  data-chapter-num="{chapter_num}"
  data-chapter-title="{esc_title}"
  data-chapter-id="{esc_cid}"
>
  <header class="book-toolbar">
    <div class="toolbar-cluster">
      <button id="btn-toc-toggle" type="button" class="toolbar-btn" title="Toggle Chapters (T)">&#9776; Chapters</button>
      <a href="index.html" class="toolbar-brand">SATYA // RULES BOOK</a>
      <span class="toolbar-crumb">{esc_part_short} &middot; {esc_title}</span>
    </div>
    <div class="toolbar-cluster">
      <div class="toolbar-group" role="group" aria-label="Book Theme">
        <button type="button" class="toolbar-btn is-active" data-set-theme="sangha-robes" title="Korean Seon grey &amp; Japanese Zen black robes with subdued saffron borders">Sangha Robes</button>
        <button type="button" class="toolbar-btn" data-set-theme="chan-sanctuary">Chan Wood</button>
        <button type="button" class="toolbar-btn" data-set-theme="tactical-hud">Tactical HUD</button>
      </div>
      <div class="toolbar-group" role="group" aria-label="Page View">
        <button type="button" class="toolbar-btn is-active" data-set-view="spread">2-Page Spread</button>
        <button type="button" class="toolbar-btn" data-set-view="single">Single Page</button>
        <button type="button" class="toolbar-btn" data-set-view="scroll">Scroll</button>
      </div>
    </div>
    <div class="toolbar-cluster">
      <button id="btn-page-prev" type="button" class="toolbar-btn" title="Previous Page (Left Arrow)">&larr; Prev</button>
      <label class="page-jump-wrap" aria-label="Jump to Page">
        <span>Pg</span>
        <input id="book-page-input" type="number" min="1" value="1"/>
        <span id="book-page-total">/ 1</span>
      </label>
      <button id="btn-page-next" type="button" class="toolbar-btn" title="Next Page (Right Arrow)">Next &rarr;</button>
      <button id="btn-book-print" type="button" class="toolbar-btn" title="Print or Save PDF">Print / PDF</button>
    </div>
  </header>
  <div class="book-shell">
    <aside id="book-sidebar" class="book-sidebar">
      <div class="book-brand">SATYA // RULES BOOK</div>
      <div class="book-sub">2d20xN Cascade &amp; Tactical Triad</div>
      <a href="../campaign-book/index.html" class="book-cross-link">Awakened Campaign Book &rarr;</a>
      <a href="../ttrpg-examples-book/index.html" class="book-cross-link">Guided Play Examples &rarr;</a>
      <a href="../manuals-book/index.html" class="book-cross-link">User Manuals &rarr;</a>
      {nav_items}
    </aside>
    <main class="book-workspace">
      <div id="book-source" class="book-source-content">
        {body_html}
      </div>
      <div id="book-stage" class="book-stage" aria-live="polite"></div>
      <div class="book-pager">
        {footer_links}
      </div>
    </main>
  </div>
</body>
</html>"#
    )
}

fn main() {
    let out_dir = Path::new("docs").join("book");
    fs::create_dir_all(&out_dir).expect("failed to create docs/book directory");
    fs::write(out_dir.join("satya_book.css"), SATYA_BOOK_CSS)
        .expect("failed to write docs/book/satya_book.css");
    fs::write(out_dir.join("satya_book.js"), SATYA_BOOK_JS)
        .expect("failed to write docs/book/satya_book.js");

    let chapters = canonical_rules_chapters();
    let mut catalog_entries = Vec::new();

    for (idx, doc) in chapters.iter().enumerate() {
        let cid = &doc.summary.chapter_id;
        let mut body = rewrite_chapter_links(&doc.rendered_html);
        if matches!(
            cid.as_str(),
            "tasks" | "tactical_triad" | "melee_combat" | "ranged_combat_and_armor"
        ) {
            body.push('\n');
            body.push_str(INTERACTIVE_WIDGET_HTML);
        }
        let prev_idx = idx.checked_sub(1);
        let next_idx = if idx + 1 < chapters.len() {
            Some(idx + 1)
        } else {
            None
        };
        let page = wrap_book_page_html(
            &doc.summary.title,
            cid,
            &body,
            &chapters,
            prev_idx,
            next_idx,
        );
        fs::write(out_dir.join(format!("{cid}.html")), page).expect("failed to write chapter html");

        catalog_entries.push(json!({
            "chapter_id": doc.summary.chapter_id,
            "part": doc.summary.part,
            "title": doc.summary.title,
            "relative_path": doc.summary.relative_path,
            "description": doc.summary.description,
            "headings": doc.summary.headings,
            "html_file": format!("{cid}.html"),
        }));
    }

    let mut ref_rows = String::new();
    for c_val in [8, 10, 12, 14, 16] {
        let tn_eff = 31 - c_val;
        for n_pairs in [2usize, 3, 4, 5] {
            let odds = paired_list_signed_margin_pmfs(
                n_pairs,
                &CascadeRollConfig::simple(20, tn_eff, 6, 6, CarryMode::MarkovStep, false, false),
            );
            let stats = compute_stats(&odds.signed_margin_pmf);
            ref_rows.push_str(&format!(
                "<tr><td><code>C={c_val}</code></td><td><code>TN_eff={tn_eff}</code></td><td><code>N={n_pairs}</code></td><td><strong>{:.1}%</strong></td><td>{:.1}%</td><td>{:.1}%</td><td><code>{:+.2}</code></td></tr>",
                odds.prob_any_success * 100.0,
                odds.prob_clean_failure * 100.0,
                odds.prob_botch_failure * 100.0,
                stats.mean
            ));
        }
    }

    let mut toc_cards = String::new();
    for (idx, doc) in chapters.iter().enumerate() {
        toc_cards.push_str(&format!(
            "<li><strong><a href=\"{}.html\">{}. {}</a></strong> <span class=\"rules-inline-code\">docs/ttrpg/{}</span><br/>{}</li>",
            doc.summary.chapter_id,
            idx + 1,
            escape_html_text(&doc.summary.title),
            escape_html_text(&doc.summary.relative_path),
            escape_html_text(&doc.summary.description)
        ));
    }

    let summary_md =
        fs::read_to_string(Path::new("docs").join("ttrpg").join("SUMMARY.md")).unwrap_or_default();
    let summary_html = rewrite_chapter_links(&render_rules_markdown_to_html(&summary_md));

    let index_body = format!(
        r#"<h1>Satya TTRPG Rules Book &amp; Interactive 2d20 Reference</h1>
<p>
  Welcome to the static HTML &amp; Marimo Rules Book generated from <code>docs/ttrpg/</code>.
  Every chapter is also accessible inside the <strong>Satya Web Client (<code>Rules Book</code> Notebook Tab)</strong>,
  via the REST API (<code>GET /api/rules</code> and <code>GET /api/rules/:chapter_id</code>), and interactively
  in Marimo (<code>marimo run notebooks/satya_rules_book.py</code>).
</p>
{INTERACTIVE_WIDGET_HTML}
<h2>Chapter Directory</h2>
<ul class="rules-list">{toc_cards}</ul>
<h2>Reference Calibration Table (<code>K = 20</code>, <code>TN_eff = 31 - C</code>, <code>&delta; = &pm;6</code>)</h2>
<div class="rules-table-wrap">
  <table class="rules-table">
    <thead>
      <tr>
        <th>Control C</th><th>TN_eff</th><th>Skill N</th>
        <th>P(Success &ge; 1)</th><th>P(Clean Fail)</th><th>P(Botch Fail)</th><th>E[Margin]</th>
      </tr>
    </thead>
    <tbody>{ref_rows}</tbody>
  </table>
</div>
{summary_html}"#
    );

    let index_html = wrap_book_page_html(
        "Table of Contents & Interactive Sandbox",
        "index",
        &index_body,
        &chapters,
        None,
        Some(0),
    );
    fs::write(out_dir.join("index.html"), index_html)
        .expect("failed to write docs/book/index.html");

    let catalog_json = json!({
        "book_title": "Satya: A Grounded Tabletop Role-Playing System",
        "chapter_count": chapters.len(),
        "chapters": catalog_entries,
    });
    fs::write(
        out_dir.join("catalog.json"),
        serde_json::to_string_pretty(&catalog_json).unwrap(),
    )
    .expect("failed to write docs/book/catalog.json");

    println!(
        "Generated Satya Static Rules Book ({} chapters + index.html + catalog.json) in {}",
        chapters.len(),
        out_dir.display()
    );
}
