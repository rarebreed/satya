//! Markdown, LaTeX Math, and Mermaid Flowchart to HTML rendering engine for the Satya TTRPG Rules Book.

pub use crate::render_mermaid_to_html;

pub fn extract_markdown_headings(markdown: &str) -> Vec<String> {
    let mut headings = Vec::new();
    let mut in_code_block = false;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code_block = !in_code_block;
            continue;
        }
        if in_code_block {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("## ")
            .or_else(|| trimmed.strip_prefix("### "))
        {
            headings.push(rest.trim().to_string());
        }
    }
    headings
}

pub use satya_schema::escape_html as escape_html_text;

/// Maps a relative Markdown link URL (such as `../01-foundation/mathematical_notation_glossary.md`)
/// to its canonical `chapter_id` if it points to one of the Satya Rules Book chapters.
pub(crate) fn resolve_markdown_link_chapter_id(url: &str) -> Option<&'static str> {
    let path_part = url.split(['#', '?']).next().unwrap_or(url).trim();
    if !path_part.ends_with(".md")
        || path_part.contains("ttrpg-examples/")
        || path_part.contains("campaign/")
    {
        return None;
    }
    let file_name = path_part.rsplit('/').next().unwrap_or(path_part);
    match file_name {
        "design_philosophy.md" | "background.md" => Some("design_philosophy"),
        "mathematical_notation_glossary.md" | "notation_glossary.md" => Some("notation_glossary"),
        "probability_and_calibration.md" | "probability.md" => Some("probability"),
        "cascading_d20_and_tasks.md" | "satya_d20_rules.md" | "tasks.md" => Some("tasks"),
        "task_requirements_catalog.md" => Some("task_requirements_catalog"),
        "action_economy_and_ooda.md" | "action_economy.md" => Some("action_economy"),
        "stealth_awareness_and_investigation.md" | "stealth_and_awareness.md" => {
            Some("stealth_and_awareness")
        }
        "characteristics_and_aptitudes.md" | "characteristics.md" => Some("characteristics"),
        "skills_and_trees.md" | "skill-design.md" => Some("skills_and_trees"),
        "skills_trees_tactical_and_social.md" => Some("skills_trees_tactical_and_social"),
        "lifepaths_and_economy.md" => Some("lifepaths_and_economy"),
        "lifepath_events_hobbies_and_factions.md" => Some("lifepath_events_hobbies_and_factions"),
        "psyche_morale_and_social_combat.md"
        | "social_interactions.md"
        | "psyche_and_social.md" => Some("psyche_and_social"),
        "tactical_triad_and_pools.md" | "combat.md" | "tactical_triad.md" => Some("tactical_triad"),
        "melee_combat.md" => Some("melee_combat"),
        "firearms_and_ballistics.md" => Some("firearms_and_ballistics"),
        "ranged_combat_and_armor.md" | "world_and_equipment_stubs.md" => {
            Some("ranged_combat_and_armor")
        }
        "arsenal_explosives_and_tactical_gear.md" | "arsenal_and_explosives.md" => {
            Some("arsenal_and_explosives")
        }
        "health_and_trauma.md" => Some("health_and_trauma"),
        "movement_encumbrance_and_vehicles.md"
        | "movement_and_vehicles.md"
        | "movement_vehicles_and_environment.md"
        | "movement_and_environment.md" => Some("movement_and_vehicles"),
        "environmental_hazards_and_survival.md" | "environmental_hazards.md" => {
            Some("environmental_hazards")
        }
        "engineering_and_weapon_design.md" | "weapon_design.md" => {
            Some("engineering_and_weapon_design")
        }
        "robotics_drones_and_ai_architecture.md" | "robotics_and_ai_architecture.md" => {
            Some("robotics_and_ai_architecture")
        }
        "electronic_warfare_and_surveillance.md" | "electronic_warfare.md" => {
            Some("electronic_warfare")
        }
        _ => None,
    }
}

fn consume_braced_group(chars: &[char], pos: usize) -> Option<(String, usize)> {
    if pos >= chars.len() || chars[pos] != '{' {
        return None;
    }
    let mut depth = 0usize;
    let mut i = pos;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() && matches!(chars[i + 1], '{' | '}') {
            i += 2;
            continue;
        }
        if chars[i] == '{' {
            depth += 1;
        } else if chars[i] == '}' {
            depth -= 1;
            if depth == 0 {
                let inner: String = chars[pos + 1..i].iter().collect();
                return Some((inner, i + 1));
            }
        }
        i += 1;
    }
    let inner: String = chars[pos + 1..].iter().collect();
    Some((inner, chars.len()))
}

fn consume_latex_script_atom(chars: &[char], pos: usize) -> (String, usize) {
    let mut i = pos;
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    if i >= chars.len() {
        return (String::new(), i);
    }
    if chars[i] == '{'
        && let Some((inner, next_i)) = consume_braced_group(chars, i)
    {
        return (render_latex_tokens(&inner), next_i);
    }
    if chars[i] == '\\' {
        let mut end = i + 1;
        while end < chars.len() && chars[end].is_ascii_alphabetic() {
            end += 1;
        }
        if end < chars.len()
            && chars[end] == '{'
            && let Some((_, after_brace)) = consume_braced_group(chars, end)
        {
            end = after_brace;
        }
        let slice: String = chars[i..end].iter().collect();
        return (render_latex_tokens(&slice), end);
    }
    let ch = chars[i];
    (escape_html_text(&ch.to_string()), i + 1)
}

fn render_latex_text_argument(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            match chars[i + 1] {
                '_' | '{' | '}' | '%' | '$' | '#' => {
                    out.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                '&' => {
                    out.push_str("&amp;");
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        match chars[i] {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(chars[i]),
        }
        i += 1;
    }
    out
}

const LATEX_SYMBOLS: &[(&str, &str)] = &[
    ("Delta", "Δ"),
    ("delta", "δ"),
    ("gamma", "γ"),
    ("Gamma", "Γ"),
    ("kappa", "κ"),
    ("mu", "μ"),
    ("sigma", "σ"),
    ("Sigma", "Σ"),
    ("alpha", "α"),
    ("beta", "β"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("vartheta", "θ"),
    ("Theta", "Θ"),
    ("lambda", "λ"),
    ("Lambda", "Λ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("Pi", "Π"),
    ("rho", "ρ"),
    ("tau", "τ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("Phi", "Φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("Psi", "Ψ"),
    ("omega", "ω"),
    ("Omega", "Ω"),
    ("times", " × "),
    ("cdot", " · "),
    ("circ", "∘"),
    ("propto", " ∝ "),
    ("pm", "±"),
    ("mp", "∓"),
    ("div", "÷"),
    ("le", " ≤ "),
    ("leq", " ≤ "),
    ("ge", " ≥ "),
    ("geq", " ≥ "),
    ("ne", " ≠ "),
    ("neq", " ≠ "),
    ("approx", " ≈ "),
    ("equiv", " ≡ "),
    ("sim", " ∼ "),
    ("ll", " ≪ "),
    ("gg", " ≫ "),
    ("implies", " ⟹ "),
    ("Rightarrow", " ⟹ "),
    ("iff", " ⟺ "),
    ("Leftrightarrow", " ⟺ "),
    ("to", " → "),
    ("rightarrow", " → "),
    ("leftarrow", " ← "),
    ("leftrightarrow", " ↔ "),
    ("mapsto", " ↦ "),
    ("in", " ∈ "),
    ("notin", " ∉ "),
    ("subset", " ⊂ "),
    ("subseteq", " ⊆ "),
    ("cup", " ∪ "),
    ("cap", " ∩ "),
    ("lfloor", "⌊"),
    ("rfloor", "⌋"),
    ("lceil", "⌈"),
    ("rceil", "⌉"),
    ("mid", " | "),
    ("vert", " | "),
    ("parallel", " ‖ "),
    ("Vert", " ‖ "),
    ("dots", "…"),
    ("ldots", "…"),
    ("cdots", "⋯"),
    ("infty", "∞"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("int", "∫"),
    ("partial", "∂"),
    ("quad", "&emsp;"),
    ("qquad", "&emsp;&emsp;"),
];

fn render_latex_tokens(expr: &str) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len() * 2 + 16);
    let mut i = 0;

    let skip_ws_group = |chars: &[char], mut idx: usize| -> Option<(String, usize)> {
        while idx < chars.len() && chars[idx].is_whitespace() {
            idx += 1;
        }
        consume_braced_group(chars, idx)
    };

    while i < chars.len() {
        let ch = chars[i];

        if ch == '\\' {
            if i + 1 >= chars.len() {
                i += 1;
                continue;
            }
            let next = chars[i + 1];
            if !next.is_ascii_alphabetic() {
                match next {
                    '_' | '{' | '}' | '%' | '$' => out.push(next),
                    '&' => out.push_str("&amp;"),
                    ',' => out.push_str("&#8201;"),
                    ';' | ':' => out.push_str("&ensp;"),
                    '!' => {}
                    ' ' => out.push_str("&nbsp;"),
                    '\\' => out.push_str("<br/>"),
                    '|' => out.push('‖'),
                    _ => out.push_str(&escape_html_text(&next.to_string())),
                }
                i += 2;
                continue;
            }

            let mut cmd_end = i + 1;
            while cmd_end < chars.len() && chars[cmd_end].is_ascii_alphabetic() {
                cmd_end += 1;
            }
            let cmd: String = chars[i + 1..cmd_end].iter().collect();
            i = cmd_end;

            if i + 1 < chars.len() && chars[i] == '\\' && chars[i + 1] == '!' {
                i += 2;
            }

            if let Some(&(_, sym)) = LATEX_SYMBOLS.iter().find(|&&(k, _)| k == cmd) {
                out.push_str(sym);
                continue;
            }

            match cmd.as_str() {
                "left" | "right" | "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl"
                | "Bigr" => {
                    while i < chars.len() && chars[i].is_whitespace() {
                        i += 1;
                    }
                    if i < chars.len() && chars[i] == '.' {
                        i += 1;
                    }
                }
                "frac" | "dfrac" | "tfrac" => {
                    let (num_raw, after_num) =
                        skip_ws_group(&chars, i).unwrap_or_else(|| (String::new(), i));
                    let (den_raw, after_den) = skip_ws_group(&chars, after_num)
                        .unwrap_or_else(|| (String::new(), after_num));
                    i = after_den;
                    out.push_str("<span class=\"math-frac\"><span class=\"math-num\">");
                    out.push_str(&render_latex_tokens(&num_raw));
                    out.push_str("</span><span class=\"math-den\">");
                    out.push_str(&render_latex_tokens(&den_raw));
                    out.push_str("</span></span>");
                }
                "sqrt" => {
                    if let Some((rad_raw, after_rad)) = skip_ws_group(&chars, i) {
                        i = after_rad;
                        out.push_str("<span class=\"math-sqrt\">√<span class=\"math-radicand\">");
                        out.push_str(&render_latex_tokens(&rad_raw));
                        out.push_str("</span></span>");
                    } else {
                        out.push('√');
                    }
                }
                "text" | "textrm" | "mathrm" | "operatorname" => {
                    if let Some((txt_raw, after_txt)) = skip_ws_group(&chars, i) {
                        i = after_txt;
                        out.push_str("<span class=\"math-roman\">");
                        out.push_str(&render_latex_text_argument(&txt_raw));
                        out.push_str("</span>");
                    }
                }
                "mathbf" | "boldsymbol" => {
                    if let Some((inner, after_grp)) = skip_ws_group(&chars, i) {
                        i = after_grp;
                        out.push_str("<strong>");
                        out.push_str(&render_latex_tokens(&inner));
                        out.push_str("</strong>");
                    }
                }
                "mathit" => {
                    if let Some((inner, after_grp)) = skip_ws_group(&chars, i) {
                        i = after_grp;
                        out.push_str("<em>");
                        out.push_str(&render_latex_tokens(&inner));
                        out.push_str("</em>");
                    }
                }
                "mathbb" | "mathcal" | "mathrel" | "underbrace" | "overbrace" => {
                    if let Some((inner, after_grp)) = skip_ws_group(&chars, i) {
                        i = after_grp;
                        out.push_str(&render_latex_tokens(&inner));
                    }
                }
                "begin" => {
                    let (env_name, after_env) =
                        skip_ws_group(&chars, i).unwrap_or_else(|| (String::new(), i));
                    i = after_env;
                    let end_marker = format!("\\end{{{env_name}}}");
                    let remaining: String = chars[i..].iter().collect();
                    if let Some(rel_end) = remaining.find(&end_marker) {
                        let body = &remaining[..rel_end];
                        i += body.chars().count() + end_marker.chars().count();
                        out.push_str(
                            "<span class=\"math-cases\"><span class=\"math-brace\">{</span><span class=\"math-cases-rows\">",
                        );
                        for row in body.split("\\\\").map(str::trim).filter(|r| !r.is_empty()) {
                            out.push_str("<span class=\"math-cases-row\">");
                            for (c_idx, col) in row.split('&').enumerate() {
                                if c_idx > 0 {
                                    out.push_str("<span class=\"math-cases-sep\">&ensp;</span>");
                                }
                                out.push_str(&render_latex_tokens(col.trim()));
                            }
                            out.push_str("</span>");
                        }
                        out.push_str("</span></span>");
                    }
                }
                "max" | "min" | "log" | "ln" | "exp" | "sin" | "cos" | "tan" | "Pr" | "sup"
                | "inf" => {
                    out.push_str("<span class=\"math-fn\">");
                    out.push_str(&cmd);
                    out.push_str("</span>");
                }
                other => out.push_str(&escape_html_text(other)),
            }
            continue;
        }

        if ch == '_' || ch == '^' {
            let tag = if ch == '_' { "sub" } else { "sup" };
            let (script_html, next_i) = consume_latex_script_atom(&chars, i + 1);
            out.push('<');
            out.push_str(tag);
            out.push('>');
            out.push_str(&script_html);
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
            i = next_i;
            continue;
        }

        if ch == '{'
            && let Some((inner, next_i)) = consume_braced_group(&chars, i)
        {
            out.push_str(&render_latex_tokens(&inner));
            i = next_i;
            continue;
        }

        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '-' => out.push('−'),
            _ => out.push(ch),
        }
        i += 1;
    }

    out
}

/// Renders a LaTeX math expression (`$...$` when `display == false`, `$$...$$` when `display == true`)
/// into structured, styled HTML.
pub fn render_latex_math_to_html(expr: &str, display: bool) -> String {
    let trimmed = expr
        .trim()
        .trim_start_matches("$$")
        .trim_end_matches("$$")
        .trim_start_matches('$')
        .trim_end_matches('$')
        .trim();
    let inner = render_latex_tokens(trimmed);
    if display {
        format!("<div class=\"rules-math-block\">{inner}</div>")
    } else {
        format!("<span class=\"rules-math-inline\">{inner}</span>")
    }
}

fn find_closing_inline_math_dollar(chars: &[char], start: usize) -> Option<usize> {
    if start + 2 > chars.len() || chars[start] != '$' {
        return None;
    }
    let first_inner = chars[start + 1];
    if first_inner == '$' || first_inner.is_whitespace() {
        return None;
    }
    let mut j = start + 1;
    while j < chars.len() {
        if chars[j] == '\\' {
            j += 2;
            continue;
        }
        if chars[j] == '`' {
            return None;
        }
        if chars[j] == '$' {
            let prev = chars[j - 1];
            let next_is_digit = j + 1 < chars.len() && chars[j + 1].is_ascii_digit();
            if !prev.is_whitespace() && !next_is_digit {
                return Some(j);
            }
            return None;
        }
        j += 1;
    }
    None
}

fn split_image_url_and_layout(url: &str) -> (&str, Option<&'static str>) {
    let trimmed = url.trim();
    let Some((base, frag)) = trimmed.split_once('#') else {
        return (trimmed, None);
    };
    let layout = match frag.trim().to_ascii_lowercase().as_str() {
        "quarter" => Some("quarter"),
        "quarter-left" | "float-left" => Some("quarter-left"),
        "quarter-right" | "float-right" => Some("quarter-right"),
        "column" | "tall" => Some("column"),
        "half" => Some("half"),
        "half-top" => Some("half-top"),
        "half-bottom" => Some("half-bottom"),
        "full" | "full-page" => Some("full"),
        "spread" | "double-spread" => Some("spread"),
        _ => None,
    };
    if layout.is_some() {
        (base.trim_end(), layout)
    } else {
        (trimmed, None)
    }
}

fn resolve_markdown_image_src(url: &str) -> String {
    let trimmed = url.trim();
    if let Some(rest) = trimmed
        .strip_prefix("../../assets/")
        .or_else(|| trimmed.strip_prefix("../assets/"))
    {
        format!("/docs-assets/{rest}")
    } else {
        trimmed.to_string()
    }
}

fn resolve_markdown_image_with_layout(url: &str) -> (String, Option<&'static str>) {
    let (base_url, layout) = split_image_url_and_layout(url);
    (resolve_markdown_image_src(base_url), layout)
}

fn parse_bracket_paren(chars: &[char], bracket_start: usize) -> Option<(String, String, usize)> {
    if bracket_start >= chars.len() || chars[bracket_start] != '[' {
        return None;
    }
    let mut depth = 0usize;
    let mut bracket_idx = None;
    for (offset, &ch) in chars[bracket_start..].iter().enumerate() {
        if ch == '[' {
            depth += 1;
        } else if ch == ']' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                bracket_idx = Some(bracket_start + offset);
                break;
            }
        }
    }
    let b_idx = bracket_idx?;
    if b_idx + 1 >= chars.len() || chars[b_idx + 1] != '(' {
        return None;
    }
    let mut paren_depth = 1usize;
    let mut in_quotes = false;
    let mut paren_idx = None;
    let mut k = b_idx + 2;
    while k < chars.len() {
        let ch = chars[k];
        if in_quotes {
            if ch == '\\' && k + 1 < chars.len() {
                k += 2;
                continue;
            }
            if ch == '"' {
                in_quotes = false;
            }
        } else {
            match ch {
                '"' => in_quotes = true,
                '(' => paren_depth += 1,
                ')' => {
                    paren_depth -= 1;
                    if paren_depth == 0 {
                        paren_idx = Some(k);
                        break;
                    }
                }
                _ => {}
            }
        }
        k += 1;
    }
    let paren_idx = paren_idx?;
    let label: String = chars[bracket_start + 1..b_idx].iter().collect();
    let url: String = chars[b_idx + 2..paren_idx].iter().collect();
    Some((label, url, paren_idx + 1))
}

fn split_markdown_link_dest_and_title(raw: &str) -> (&str, Option<&str>) {
    let trimmed = raw.trim();
    if let Some(without_end_quote) = trimmed.strip_suffix('"')
        && let Some(quote_start) = without_end_quote.find('"')
    {
        let before = without_end_quote[..quote_start].trim_end();
        let title = &without_end_quote[quote_start + 1..];
        if !before.is_empty()
            && without_end_quote[before.len()..quote_start]
                .chars()
                .any(char::is_whitespace)
        {
            return (before.trim_matches(|c| c == '<' || c == '>'), Some(title));
        }
    }
    (trimmed.trim_matches(|c| c == '<' || c == '>'), None)
}

fn parse_standalone_markdown_image(trimmed: &str) -> Option<(String, String)> {
    if !trimmed.starts_with("![") || !trimmed.ends_with(')') {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let (alt, url, end_idx) = parse_bracket_paren(&chars, 1)?;
    if end_idx == chars.len() {
        Some((alt, url))
    } else {
        None
    }
}

/// Validates that a Markdown link or image URL does not use an executable/unsafe URI scheme.
pub(crate) fn is_safe_markdown_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("file:")
    {
        return false;
    }
    if trimmed.starts_with('#')
        || trimmed.starts_with('/')
        || trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || lower.starts_with("https://")
        || lower.starts_with("http://")
    {
        return true;
    }
    !trimmed
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .contains(':')
}

/// Formats inline Markdown syntax (inline code `` `...` ``, display math `$$...$$`, inline math `$...$`,
/// bold `**...**`, italic `*...*`, images `![alt](src)`, and links `[label](href)`).
pub fn format_inline_markdown(line: &str) -> String {
    let mut result = String::with_capacity(line.len() + 48);
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '`'
            && let Some(end_offset) = chars[i + 1..].iter().position(|&c| c == '`')
        {
            let code_end = i + 1 + end_offset;
            let code_text: String = chars[i + 1..code_end].iter().collect();
            result.push_str("<code class=\"rules-inline-code\">");
            result.push_str(&escape_html_text(&code_text));
            result.push_str("</code>");
            i = code_end + 1;
            continue;
        }

        if i + 1 < chars.len()
            && chars[i] == '$'
            && chars[i + 1] == '$'
            && let Some(end_offset) = chars[i + 2..]
                .windows(2)
                .position(|w| w[0] == '$' && w[1] == '$')
        {
            let math_end = i + 2 + end_offset;
            let math_expr: String = chars[i + 2..math_end].iter().collect();
            result.push_str(&render_latex_math_to_html(&math_expr, true));
            i = math_end + 2;
            continue;
        }

        if chars[i] == '$'
            && let Some(math_end) = find_closing_inline_math_dollar(&chars, i)
        {
            let math_expr: String = chars[i + 1..math_end].iter().collect();
            result.push_str(&render_latex_math_to_html(&math_expr, false));
            i = math_end + 1;
            continue;
        }

        if i + 2 < chars.len()
            && chars[i] == '*'
            && chars[i + 1] == '*'
            && chars[i + 2] == '*'
            && let Some(end_offset) = chars[i + 3..]
                .windows(3)
                .position(|w| w[0] == '*' && w[1] == '*' && w[2] == '*')
        {
            let end_idx = i + 3 + end_offset;
            let inner: String = chars[i + 3..end_idx].iter().collect();
            result.push_str("<strong><em>");
            result.push_str(&format_inline_markdown(&inner));
            result.push_str("</em></strong>");
            i = end_idx + 3;
            continue;
        }

        if i + 1 < chars.len()
            && chars[i] == '*'
            && chars[i + 1] == '*'
            && let Some(end_offset) = chars[i + 2..]
                .windows(2)
                .position(|w| w[0] == '*' && w[1] == '*')
        {
            let bold_end = i + 2 + end_offset;
            let inner: String = chars[i + 2..bold_end].iter().collect();
            result.push_str("<strong>");
            result.push_str(&format_inline_markdown(&inner));
            result.push_str("</strong>");
            i = bold_end + 2;
            continue;
        }

        if chars[i] == '*'
            && i + 1 < chars.len()
            && !chars[i + 1].is_whitespace()
            && let Some(end_offset) = chars[i + 1..].iter().position(|&c| c == '*')
        {
            let em_end = i + 1 + end_offset;
            if !chars[em_end - 1].is_whitespace() {
                let inner: String = chars[i + 1..em_end].iter().collect();
                result.push_str("<em>");
                result.push_str(&format_inline_markdown(&inner));
                result.push_str("</em>");
                i = em_end + 1;
                continue;
            }
        }

        if chars[i] == '!'
            && let Some((alt, url, next_i)) = parse_bracket_paren(&chars, i + 1)
        {
            let (resolved_src, layout) = resolve_markdown_image_with_layout(&url);
            if is_safe_markdown_url(&resolved_src) {
                result.push_str("<img class=\"rules-image");
                if let Some(hint) = layout {
                    result.push_str(" rules-image--");
                    result.push_str(hint);
                }
                result.push_str("\" src=\"");
                result.push_str(&escape_html_text(&resolved_src));
                result.push_str("\" alt=\"");
                result.push_str(&escape_html_text(&alt));
                result.push_str("\" loading=\"lazy\"/>");
            } else {
                result.push_str(&escape_html_text(&alt));
            }
            i = next_i;
            continue;
        }

        if let Some((label, raw_url, next_i)) = parse_bracket_paren(&chars, i) {
            let (url, title) = split_markdown_link_dest_and_title(&raw_url);
            let safe_url = is_safe_markdown_url(url);
            if safe_url {
                let lower = url.trim().to_ascii_lowercase();
                let is_external = lower.starts_with("http://") || lower.starts_with("https://");
                result.push_str("<a class=\"rules-link\" href=\"");
                result.push_str(&escape_html_text(url));
                result.push('"');
                if let Some(title_text) = title {
                    result.push_str(" title=\"");
                    result.push_str(&escape_html_text(title_text));
                    result.push('"');
                }
                if is_external {
                    result.push_str(" target=\"_blank\" rel=\"noopener noreferrer\"");
                } else if let Some(target_chapter) = resolve_markdown_link_chapter_id(url) {
                    result.push_str(" data-rules-chapter=\"");
                    result.push_str(target_chapter);
                    result.push_str("\" onclick=\"if(window.satyaSelectRulesChapter){window.satyaSelectRulesChapter('");
                    result.push_str(target_chapter);
                    result.push_str("');return false;}\"");
                }
                result.push('>');
                result.push_str(&format_inline_markdown(&label));
                result.push_str("</a>");
            } else {
                result.push_str(&format_inline_markdown(&label));
            }
            i = next_i;
            continue;
        }

        match chars[i] {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&#39;"),
            ch => result.push(ch),
        }
        i += 1;
    }
    result
}

fn split_markdown_table_cells(row_str: &str) -> Vec<String> {
    let inner = row_str.trim().trim_matches('|');
    let chars: Vec<char> = inner.chars().collect();
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut in_code = false;
    let mut in_math = false;
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' && i + 1 < chars.len() && chars[i + 1] == '|' {
            current.push('|');
            i += 2;
            continue;
        }
        if ch == '`' {
            in_code = !in_code;
            current.push(ch);
            i += 1;
            continue;
        }
        if ch == '$' && !in_code {
            if in_math {
                in_math = false;
            } else if find_closing_inline_math_dollar(&chars, i).is_some() {
                in_math = true;
            }
            current.push(ch);
            i += 1;
            continue;
        }
        if ch == '|' && !in_code && !in_math {
            cells.push(current.trim().to_string());
            current.clear();
            i += 1;
            continue;
        }
        current.push(ch);
        i += 1;
    }
    cells.push(current.trim().to_string());
    cells
}

pub fn slugify_heading(title: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    slug.trim_end_matches('-').to_string()
}

fn consume_list_item_body<'a>(
    html: &mut String,
    lines: &[&'a str],
    mut i: usize,
    first_rest: &'a str,
) -> usize {
    html.push_str("<li>");
    let mut item_prose = vec![first_rest];
    while i < lines.len() {
        let next_raw = lines[i];
        let next_trim = next_raw.trim();
        let is_indented = next_raw.starts_with("  ") || next_raw.starts_with('\t');
        let is_top_bullet =
            !is_indented && (next_trim.starts_with("- ") || next_trim.starts_with("* "));
        let is_top_ordered = !is_indented
            && next_trim
                .split_once(". ")
                .is_some_and(|(p, _)| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
        let is_new_block = next_trim.is_empty()
            || next_trim == "---"
            || next_trim == "***"
            || next_trim.eq_ignore_ascii_case("<!-- pagebreak -->")
            || next_trim.eq_ignore_ascii_case("<!-- colbreak -->")
            || next_trim.starts_with('#')
            || next_trim.starts_with("```")
            || next_trim.starts_with('>')
            || (next_trim.starts_with('|') && next_trim.ends_with('|'))
            || (!is_indented && next_trim.starts_with("$$"));

        if is_new_block || is_top_bullet || is_top_ordered {
            break;
        }
        if is_indented && next_trim.starts_with("$$") {
            if !item_prose.is_empty() {
                html.push_str(&format_inline_markdown(&item_prose.join(" ")));
                item_prose.clear();
            }
            html.push_str(&render_latex_math_to_html(next_trim, true));
            i += 1;
        } else if is_indented
            && let Some(sub_rest) = next_trim
                .strip_prefix("- ")
                .or_else(|| next_trim.strip_prefix("* "))
        {
            if !item_prose.is_empty() {
                html.push_str(&format_inline_markdown(&item_prose.join(" ")));
                item_prose.clear();
            }
            let mut sub_prose = vec![sub_rest];
            i += 1;
            while i < lines.len() {
                let sub_raw = lines[i];
                let sub_trim = sub_raw.trim();
                if !sub_trim.is_empty()
                    && (sub_raw.starts_with("    ") || sub_raw.starts_with('\t'))
                    && !sub_trim.starts_with("- ")
                    && !sub_trim.starts_with("* ")
                    && !sub_trim.starts_with("$$")
                {
                    sub_prose.push(sub_trim);
                    i += 1;
                } else {
                    break;
                }
            }
            html.push_str("<div class=\"rules-sublist-item\">• ");
            html.push_str(&format_inline_markdown(&sub_prose.join(" ")));
            html.push_str("</div>");
        } else {
            item_prose.push(next_trim);
            i += 1;
        }
    }
    if !item_prose.is_empty() {
        html.push_str(&format_inline_markdown(&item_prose.join(" ")));
    }
    html.push_str("</li>");
    i
}

fn is_ordered_list_line(trimmed: &str) -> Option<&str> {
    let (prefix, rest) = trimmed.split_once(". ")?;
    if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) {
        Some(rest)
    } else {
        None
    }
}

fn render_markdown_table(html: &mut String, lines: &[&str], mut i: usize) -> usize {
    let mut table_rows = Vec::new();
    while i < lines.len() {
        let row_trim = lines[i].trim();
        if row_trim.starts_with('|') && row_trim.ends_with('|') {
            table_rows.push(row_trim);
            i += 1;
        } else {
            break;
        }
    }
    html.push_str("<div class=\"rules-table-wrap\"><table class=\"rules-table\">");
    let mut header_emitted = false;
    for row_str in &table_rows {
        let cells = split_markdown_table_cells(row_str);
        let is_sep = cells
            .iter()
            .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '));
        if is_sep {
            continue;
        }
        if !header_emitted {
            html.push_str("<thead><tr>");
            for cell in &cells {
                html.push_str("<th>");
                html.push_str(&format_inline_markdown(cell));
                html.push_str("</th>");
            }
            html.push_str("</tr></thead><tbody>");
            header_emitted = true;
        } else {
            html.push_str("<tr>");
            for cell in &cells {
                html.push_str("<td>");
                html.push_str(&format_inline_markdown(cell));
                html.push_str("</td>");
            }
            html.push_str("</tr>");
        }
    }
    if header_emitted {
        html.push_str("</tbody>");
    }
    html.push_str("</table></div>");
    i
}

struct CalloutSpec {
    tag: &'static str,
    classes: &'static str,
    label: Option<String>,
    body_start: usize,
}

fn parse_callout_header(first: &str) -> CalloutSpec {
    const TAGS: &[(&str, &str, &str, &str)] = &[
        (
            "[!NOTE]",
            "blockquote",
            "rules-alert rules-alert-note",
            "NOTE",
        ),
        ("[!TIP]", "blockquote", "rules-alert rules-alert-tip", "TIP"),
        (
            "[!IMPORTANT]",
            "blockquote",
            "rules-alert rules-alert-important",
            "IMPORTANT",
        ),
        (
            "[!WARNING]",
            "blockquote",
            "rules-alert rules-alert-warning",
            "WARNING",
        ),
        (
            "[!CAUTION]",
            "blockquote",
            "rules-alert rules-alert-caution",
            "CAUTION",
        ),
        (
            "[!SIDEBAR]",
            "aside",
            "rules-alert rules-sidebar",
            "SIDEBAR",
        ),
        (
            "[!EXAMPLE]",
            "aside",
            "rules-alert rules-example",
            "AT THE TABLE",
        ),
        (
            "[!DOSSIER]",
            "aside",
            "rules-alert rules-dossier",
            "FIELD DOSSIER",
        ),
        (
            "[!LORE]",
            "aside",
            "rules-alert rules-dossier",
            "FIELD DOSSIER",
        ),
        (
            "[!STATBLOCK]",
            "aside",
            "rules-alert rules-statblock",
            "SPECIFICATION",
        ),
    ];
    let first_trim = first.trim();
    for &(prefix, html_tag, classes, default_label) in TAGS {
        if first_trim.len() >= prefix.len()
            && first_trim[..prefix.len()].eq_ignore_ascii_case(prefix)
            && (first_trim.len() == prefix.len()
                || first_trim.as_bytes()[prefix.len()].is_ascii_whitespace())
        {
            let custom = first_trim[prefix.len()..].trim();
            let label = if custom.is_empty() {
                default_label.to_string()
            } else {
                custom.to_string()
            };
            return CalloutSpec {
                tag: html_tag,
                classes,
                label: Some(label),
                body_start: 1,
            };
        }
    }
    CalloutSpec {
        tag: "blockquote",
        classes: "rules-blockquote",
        label: None,
        body_start: 0,
    }
}

fn render_callout_body(html: &mut String, quote_lines: &[&str]) {
    let mut q = 0;
    while q < quote_lines.len() {
        let trimmed = quote_lines[q].trim();
        if trimmed.is_empty() {
            q += 1;
            continue;
        }
        if trimmed == "---" || trimmed == "***" {
            html.push_str("<hr class=\"rules-divider\"/>");
            q += 1;
            continue;
        }
        if trimmed.starts_with("$$") {
            let mut math_lines = vec![trimmed];
            if !trimmed.ends_with("$$") || trimmed.len() == 2 {
                q += 1;
                while q < quote_lines.len() {
                    math_lines.push(quote_lines[q].trim());
                    if quote_lines[q].trim().ends_with("$$") {
                        break;
                    }
                    q += 1;
                }
            }
            q += 1;
            html.push_str(&render_latex_math_to_html(&math_lines.join("\n"), true));
            continue;
        }
        if let Some(h_text) = trimmed
            .strip_prefix("#### ")
            .or_else(|| trimmed.strip_prefix("### "))
            .or_else(|| trimmed.strip_prefix("## "))
        {
            html.push_str("<h4 class=\"rules-callout-heading\">");
            html.push_str(&format_inline_markdown(h_text));
            html.push_str("</h4>");
            q += 1;
            continue;
        }
        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            q = render_markdown_table(html, quote_lines, q);
            continue;
        }
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            html.push_str("<ul class=\"rules-list\">");
            while q < quote_lines.len() {
                let item_trim = quote_lines[q].trim();
                if let Some(rest) = item_trim
                    .strip_prefix("- ")
                    .or_else(|| item_trim.strip_prefix("* "))
                {
                    q = consume_list_item_body(html, quote_lines, q + 1, rest);
                } else {
                    break;
                }
            }
            html.push_str("</ul>");
            continue;
        }
        if is_ordered_list_line(trimmed).is_some() {
            html.push_str("<ol class=\"rules-list rules-list-ordered\">");
            while q < quote_lines.len() {
                let item_trim = quote_lines[q].trim();
                if let Some(rest) = is_ordered_list_line(item_trim) {
                    q = consume_list_item_body(html, quote_lines, q + 1, rest);
                } else {
                    break;
                }
            }
            html.push_str("</ol>");
            continue;
        }

        let mut q_para = Vec::new();
        while q < quote_lines.len() {
            let p_trim = quote_lines[q].trim();
            if p_trim.is_empty()
                || p_trim == "---"
                || p_trim == "***"
                || p_trim.starts_with('#')
                || p_trim.starts_with("$$")
                || (p_trim.starts_with('|') && p_trim.ends_with('|'))
                || p_trim.starts_with("- ")
                || p_trim.starts_with("* ")
                || is_ordered_list_line(p_trim).is_some()
            {
                break;
            }
            q_para.push(p_trim);
            q += 1;
        }
        if !q_para.is_empty() {
            html.push_str("<p>");
            html.push_str(&format_inline_markdown(&q_para.join(" ")));
            html.push_str("</p>");
        }
    }
}

/// Embedded chat channel tag inside a mixed-channel Markdown message (`> [!OOC]`, ```` ```ooc ````,
/// `> [!IC]`, or ```` ```ic ````).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddedChatChannel {
    /// Embedded In-Character (`IN_CHARACTER`) roleplay block inside an Out-of-Character message.
    InCharacter,
    /// Embedded Out-of-Character (`OUT_OF_CHARACTER`) table-talk block inside an In-Character message.
    OutOfCharacter,
}

/// Summary of embedded `IN_CHARACTER` / `OUT_OF_CHARACTER` blocks and outer message text found in a Markdown chat body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EmbeddedChatChannelSummary {
    /// Whether the Markdown contains one or more embedded `OUT_OF_CHARACTER` blocks.
    pub has_embedded_ooc: bool,
    /// Whether the Markdown contains one or more embedded `IN_CHARACTER` blocks.
    pub has_embedded_ic: bool,
    /// Whether the Markdown contains any non-empty text outside embedded IC/OOC blocks.
    pub has_outer_text: bool,
}

fn parse_embedded_channel_fence_header(
    lang_and_title: &str,
) -> Option<(EmbeddedChatChannel, String)> {
    let trimmed = lang_and_title.trim();
    let (lang, custom_title) = match trimmed.find(|c: char| c.is_ascii_whitespace()) {
        Some(idx) => (&trimmed[..idx], trimmed[idx..].trim()),
        None => (trimmed, ""),
    };
    let (channel, base_title) =
        if lang.eq_ignore_ascii_case("ooc") || lang.eq_ignore_ascii_case("out_of_character") {
            (EmbeddedChatChannel::OutOfCharacter, "OUT OF CHARACTER")
        } else if lang.eq_ignore_ascii_case("ic") || lang.eq_ignore_ascii_case("in_character") {
            (EmbeddedChatChannel::InCharacter, "IN CHARACTER")
        } else {
            return None;
        };
    let title = if custom_title.is_empty() {
        base_title.to_string()
    } else {
        format!("{base_title} · {custom_title}")
    };
    Some((channel, title))
}

fn parse_embedded_channel_callout_first_line(
    first: &str,
) -> Option<(EmbeddedChatChannel, &'static str, &str)> {
    const TAGS: &[(&str, EmbeddedChatChannel, &str)] = &[
        (
            "[!OOC]",
            EmbeddedChatChannel::OutOfCharacter,
            "OUT OF CHARACTER",
        ),
        (
            "[!OUT_OF_CHARACTER]",
            EmbeddedChatChannel::OutOfCharacter,
            "OUT OF CHARACTER",
        ),
        ("[!IC]", EmbeddedChatChannel::InCharacter, "IN CHARACTER"),
        (
            "[!IN_CHARACTER]",
            EmbeddedChatChannel::InCharacter,
            "IN CHARACTER",
        ),
    ];
    let first_trim = first.trim();
    for &(prefix, channel, title) in TAGS {
        if first_trim.len() >= prefix.len()
            && first_trim[..prefix.len()].eq_ignore_ascii_case(prefix)
            && (first_trim.len() == prefix.len()
                || first_trim.as_bytes()[prefix.len()].is_ascii_whitespace())
        {
            let trailing = first_trim[prefix.len()..].trim();
            return Some((channel, title, trailing));
        }
    }
    None
}

fn render_embedded_channel_block(
    html: &mut String,
    channel: EmbeddedChatChannel,
    title: &str,
    body_lines: &[&str],
) {
    let (classes, channel_attr) = match channel {
        EmbeddedChatChannel::OutOfCharacter => ("rules-alert rules-chat-ooc", "OUT_OF_CHARACTER"),
        EmbeddedChatChannel::InCharacter => ("rules-alert rules-chat-ic", "IN_CHARACTER"),
    };
    html.push_str("<aside class=\"");
    html.push_str(classes);
    html.push_str("\" data-chat-channel=\"");
    html.push_str(channel_attr);
    html.push_str("\"><div class=\"rules-alert-title\">");
    html.push_str(&format_inline_markdown(title));
    html.push_str("</div>");
    render_callout_body(html, body_lines);
    html.push_str("</aside>");
}

/// Extracted In-Character (`IC`) and Out-of-Character (`OOC`) segments split from a chat message.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ParsedChatChannelSegments {
    /// Primary outer channel (`"IN_CHARACTER"` or `"OUT_OF_CHARACTER"`).
    pub primary_channel: String,
    /// Combined In-Character narrative text.
    pub ic_text: String,
    /// Combined Out-of-Character table-talk / rules query text.
    pub ooc_text: String,
    /// Whether one or more embedded `OUT_OF_CHARACTER` blocks were present.
    pub has_embedded_ooc: bool,
    /// Whether one or more embedded `IN_CHARACTER` blocks were present.
    pub has_embedded_ic: bool,
}

/// Scans and splits a Markdown chat body into [`ParsedChatChannelSegments`] using the canonical
/// fenced-block (```` ```ooc ```` / ```` ```ic ````) and callout (`> [!OOC]` / `> [!IC]`) rules.
#[must_use]
pub fn parse_chat_channel_segments(
    markdown: &str,
    channel_context: &str,
) -> ParsedChatChannelSegments {
    let primary_channel = if channel_context
        .trim()
        .eq_ignore_ascii_case("OUT_OF_CHARACTER")
    {
        "OUT_OF_CHARACTER"
    } else {
        "IN_CHARACTER"
    };
    let lines: Vec<&str> = markdown.lines().collect();
    let mut outer_lines: Vec<&str> = Vec::new();
    let mut embedded_ooc_blocks: Vec<String> = Vec::new();
    let mut embedded_ic_blocks: Vec<String> = Vec::new();
    let mut has_embedded_ooc = false;
    let mut has_embedded_ic = false;

    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some(lang) = trimmed.strip_prefix("```") {
            let start_i = i;
            i += 1;
            let mut block_lines: Vec<&str> = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                block_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            match parse_embedded_channel_fence_header(lang) {
                Some((EmbeddedChatChannel::OutOfCharacter, _)) => {
                    has_embedded_ooc = true;
                    let body = block_lines.join("\n").trim().to_string();
                    if !body.is_empty() {
                        embedded_ooc_blocks.push(body);
                    }
                }
                Some((EmbeddedChatChannel::InCharacter, _)) => {
                    has_embedded_ic = true;
                    let body = block_lines.join("\n").trim().to_string();
                    if !body.is_empty() {
                        embedded_ic_blocks.push(body);
                    }
                }
                None => outer_lines.extend_from_slice(&lines[start_i..i]),
            }
            continue;
        }
        if trimmed.starts_with('>') {
            let start_i = i;
            let mut quote_lines: Vec<&str> = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('>') {
                let after_gt = lines[i].trim().strip_prefix('>').unwrap_or("");
                let stripped = after_gt.strip_prefix(' ').unwrap_or(after_gt);
                quote_lines.push(stripped);
                i += 1;
            }
            let first = quote_lines.first().copied().unwrap_or("");
            match parse_embedded_channel_callout_first_line(first) {
                Some((channel, _, trailing)) => {
                    let mut body_parts: Vec<&str> = Vec::new();
                    if !trailing.is_empty() {
                        body_parts.push(trailing);
                    }
                    body_parts.extend_from_slice(&quote_lines[1..]);
                    let body = body_parts.join("\n").trim().to_string();
                    match channel {
                        EmbeddedChatChannel::OutOfCharacter => {
                            has_embedded_ooc = true;
                            if !body.is_empty() {
                                embedded_ooc_blocks.push(body);
                            }
                        }
                        EmbeddedChatChannel::InCharacter => {
                            has_embedded_ic = true;
                            if !body.is_empty() {
                                embedded_ic_blocks.push(body);
                            }
                        }
                    }
                }
                None => outer_lines.extend_from_slice(&lines[start_i..i]),
            }
            continue;
        }
        outer_lines.push(lines[i]);
        i += 1;
    }

    let outer_text = outer_lines.join("\n").trim().to_string();
    let (ic_parts, ooc_parts) = if primary_channel == "OUT_OF_CHARACTER" {
        let mut ooc = Vec::new();
        if !outer_text.is_empty() {
            ooc.push(outer_text);
        }
        ooc.extend(embedded_ooc_blocks);
        (embedded_ic_blocks, ooc)
    } else {
        let mut ic = Vec::new();
        if !outer_text.is_empty() {
            ic.push(outer_text);
        }
        ic.extend(embedded_ic_blocks);
        (ic, embedded_ooc_blocks)
    };

    ParsedChatChannelSegments {
        primary_channel: primary_channel.to_string(),
        ic_text: ic_parts.join("\n\n"),
        ooc_text: ooc_parts.join("\n\n"),
        has_embedded_ooc,
        has_embedded_ic,
    }
}

/// Scans a Markdown chat body for embedded `> [!OOC]` / ```` ```ooc ```` and `> [!IC]` / ```` ```ic ```` blocks
/// while ignoring tags nested inside regular fenced code blocks.
#[must_use]
pub fn inspect_embedded_chat_channels(markdown: &str) -> EmbeddedChatChannelSummary {
    let segs = parse_chat_channel_segments(markdown, "IN_CHARACTER");
    EmbeddedChatChannelSummary {
        has_embedded_ooc: segs.has_embedded_ooc,
        has_embedded_ic: segs.has_embedded_ic,
        has_outer_text: !segs.ic_text.is_empty() && !markdown.lines().all(|l| l.trim().is_empty()),
    }
}

/// Renders a canonical Satya TTRPG Markdown chapter into structured, safe HTML suitable for
/// the `satya-web` Rules Book pane and static book export.
pub fn render_rules_markdown_to_html(markdown: &str) -> String {
    let mut html = String::with_capacity(markdown.len() * 3 / 2);
    html.push_str("<article class=\"satya-rules-article\">");

    let lines: Vec<&str> = markdown.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if trimmed == "---" || trimmed == "***" {
            html.push_str("<hr class=\"rules-divider\"/>");
            i += 1;
            continue;
        }

        if trimmed.eq_ignore_ascii_case("<!-- pagebreak -->") {
            html.push_str(
                "<div class=\"rules-page-break\" data-break=\"page\" aria-hidden=\"true\"></div>",
            );
            i += 1;
            continue;
        }

        if trimmed.eq_ignore_ascii_case("<!-- colbreak -->") {
            html.push_str(
                "<div class=\"rules-col-break\" data-break=\"column\" aria-hidden=\"true\"></div>",
            );
            i += 1;
            continue;
        }

        if let Some(lang) = trimmed.strip_prefix("```") {
            let lang_clean = lang.trim();
            i += 1;
            let mut block_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                block_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            if let Some((channel, title)) = parse_embedded_channel_fence_header(lang_clean) {
                render_embedded_channel_block(&mut html, channel, &title, &block_lines);
            } else if lang_clean.eq_ignore_ascii_case("mermaid") {
                let block_content = block_lines.join("\n");
                html.push_str(&render_mermaid_to_html(&block_content));
            } else {
                let block_content = block_lines.join("\n");
                html.push_str("<pre class=\"rules-code-block\"><code data-lang=\"");
                html.push_str(&escape_html_text(lang_clean));
                html.push_str("\">");
                html.push_str(&escape_html_text(&block_content));
                html.push_str("</code></pre>");
            }
            continue;
        }

        if trimmed.starts_with("$$") {
            let mut math_lines = vec![trimmed];
            if !trimmed.ends_with("$$") || trimmed.len() == 2 {
                i += 1;
                while i < lines.len() {
                    math_lines.push(lines[i].trim());
                    if lines[i].trim().ends_with("$$") {
                        break;
                    }
                    i += 1;
                }
            }
            i += 1;
            html.push_str(&render_latex_math_to_html(&math_lines.join("\n"), true));
            continue;
        }

        if let Some((tag, h_text)) = trimmed
            .strip_prefix("#### ")
            .map(|t| ("h4", t))
            .or_else(|| trimmed.strip_prefix("### ").map(|t| ("h3", t)))
            .or_else(|| trimmed.strip_prefix("## ").map(|t| ("h2", t)))
            .or_else(|| trimmed.strip_prefix("# ").map(|t| ("h1", t)))
        {
            let slug = slugify_heading(h_text);
            html.push('<');
            html.push_str(tag);
            html.push_str(" id=\"");
            html.push_str(&slug);
            html.push_str("\">");
            html.push_str(&format_inline_markdown(h_text));
            html.push_str("</");
            html.push_str(tag);
            html.push('>');
            i += 1;
            continue;
        }

        if let Some((alt, url)) = parse_standalone_markdown_image(trimmed) {
            let (resolved_src, layout) = resolve_markdown_image_with_layout(&url);
            html.push_str("<figure class=\"rules-figure");
            if let Some(hint) = layout {
                html.push_str(" rules-figure--");
                html.push_str(hint);
                html.push_str("\" data-layout=\"");
                html.push_str(hint);
            }
            html.push_str("\"><img class=\"rules-image\" src=\"");
            html.push_str(&escape_html_text(&resolved_src));
            html.push_str("\" alt=\"");
            html.push_str(&escape_html_text(&alt));
            html.push_str("\" loading=\"lazy\"/>");
            if !alt.trim().is_empty() {
                html.push_str("<figcaption class=\"rules-figcaption\">");
                html.push_str(&format_inline_markdown(alt.trim()));
                html.push_str("</figcaption>");
            }
            html.push_str("</figure>");
            i += 1;
            continue;
        }

        if trimmed.starts_with('>') {
            let mut quote_lines = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('>') {
                let after_gt = lines[i].trim().strip_prefix('>').unwrap_or("");
                let stripped = after_gt.strip_prefix(' ').unwrap_or(after_gt);
                quote_lines.push(stripped);
                i += 1;
            }
            let first = quote_lines.first().copied().unwrap_or("");
            if let Some((channel, title, trailing)) =
                parse_embedded_channel_callout_first_line(first)
            {
                let mut body_lines = Vec::with_capacity(quote_lines.len());
                if !trailing.is_empty() {
                    body_lines.push(trailing);
                }
                body_lines.extend_from_slice(&quote_lines[1..]);
                render_embedded_channel_block(&mut html, channel, title, &body_lines);
                continue;
            }
            let spec = parse_callout_header(first);

            html.push('<');
            html.push_str(spec.tag);
            html.push_str(" class=\"");
            html.push_str(spec.classes);
            html.push_str("\">");
            if let Some(label) = spec.label {
                html.push_str("<div class=\"rules-alert-title\">");
                html.push_str(&format_inline_markdown(&label));
                html.push_str("</div>");
            }
            render_callout_body(&mut html, &quote_lines[spec.body_start..]);
            html.push_str("</");
            html.push_str(spec.tag);
            html.push('>');
            continue;
        }

        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            i = render_markdown_table(&mut html, &lines, i);
            continue;
        }

        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            html.push_str("<ul class=\"rules-list\">");
            while i < lines.len() {
                let item_trim = lines[i].trim();
                if let Some(rest) = item_trim
                    .strip_prefix("- ")
                    .or_else(|| item_trim.strip_prefix("* "))
                {
                    i = consume_list_item_body(&mut html, &lines, i + 1, rest);
                } else {
                    break;
                }
            }
            html.push_str("</ul>");
            continue;
        }

        if is_ordered_list_line(trimmed).is_some() {
            html.push_str("<ol class=\"rules-list rules-list-ordered\">");
            while i < lines.len() {
                let item_trim = lines[i].trim();
                if let Some(rest) = is_ordered_list_line(item_trim) {
                    i = consume_list_item_body(&mut html, &lines, i + 1, rest);
                } else {
                    break;
                }
            }
            html.push_str("</ol>");
            continue;
        }

        let mut para_lines = Vec::new();
        while i < lines.len() {
            let p_trim = lines[i].trim();
            if p_trim.is_empty()
                || p_trim.starts_with('#')
                || p_trim.starts_with("```")
                || p_trim.starts_with("$$")
                || p_trim.starts_with('>')
                || (p_trim.starts_with('|') && p_trim.ends_with('|'))
                || p_trim.starts_with("- ")
                || p_trim.starts_with("* ")
                || p_trim.starts_with("![")
                || p_trim == "---"
                || p_trim == "***"
                || p_trim.eq_ignore_ascii_case("<!-- pagebreak -->")
                || p_trim.eq_ignore_ascii_case("<!-- colbreak -->")
            {
                break;
            }
            para_lines.push(p_trim);
            i += 1;
        }
        if !para_lines.is_empty() {
            html.push_str("<p>");
            html.push_str(&format_inline_markdown(&para_lines.join(" ")));
            html.push_str("</p>");
        }
    }

    html.push_str("</article>");
    html
}
