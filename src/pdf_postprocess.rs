//! Post-processing and quality heuristics for PDF markdown extraction.

use std::collections::{HashMap, HashSet};

use regex::Regex;
use unpdf::render::{PageMarkerStyle, RenderOptions, TableFallback};

use crate::warnings::{ConversionWarning, WarningCode, WarningSeverity};

/// Result of PDF markdown post-processing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostprocessResult {
    pub text: String,
    pub metrics: PostprocessMetrics,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostprocessMetrics {
    pub boilerplate_lines_removed: usize,
    pub boilerplate_blocks_removed: usize,
    pub split_word_fixes: usize,
    pub repetitive_line_ratio_percent: u32,
}

/// Render options tuned for LLM ingestion (PDF-0.5+).
pub fn llm_render_options() -> RenderOptions {
    RenderOptions::new()
        .with_aggressive_cleanup()
        .with_table_fallback(TableFallback::Html)
        .with_max_heading(3)
        .with_page_markers(PageMarkerStyle::Comment)
}

/// Apply mail2llm post-processing after `unpdf::render::to_markdown`.
pub fn postprocess_pdf_markdown(text: &str) -> PostprocessResult {
    let mut metrics = PostprocessMetrics::default();
    let mut out = text.to_string();

    out = convert_page_markers(&out);

    let (deduped_lines, removed_lines) = dedupe_boilerplate_lines(&out);
    out = deduped_lines;
    metrics.boilerplate_lines_removed = removed_lines;

    let (stripped, removed_margins) = strip_per_page_margins(&out);
    out = stripped;
    metrics.boilerplate_lines_removed += removed_margins;

    let (deduped_blocks, removed_blocks) = dedupe_boilerplate_blocks(&out);
    out = deduped_blocks;
    metrics.boilerplate_blocks_removed = removed_blocks;

    let (scattered, removed_scattered) = strip_scattered_boilerplate(&out);
    out = scattered;
    metrics.boilerplate_lines_removed += removed_scattered;

    let (runs_stripped, removed_runs) = strip_intrapage_boilerplate_runs(&out);
    out = runs_stripped;
    metrics.boilerplate_blocks_removed += removed_runs;

    let (fixed, fixes) = fix_split_words(&out);
    out = fixed;
    metrics.split_word_fixes = fixes;

    out = collapse_blank_lines(&out, 2);
    metrics.repetitive_line_ratio_percent = repetitive_line_ratio(&out);

    PostprocessResult { text: out, metrics }
}

/// Map unpdf extraction quality and post-process metrics to conversion warnings.
pub fn pdf_quality_warnings(
    extraction_warning: Option<String>,
    metrics: &PostprocessMetrics,
) -> Vec<ConversionWarning> {
    let mut warnings = Vec::new();

    if let Some(message) = extraction_warning {
        warnings.push(ConversionWarning::new(
            WarningCode::PdfPartialExtraction,
            message,
            WarningSeverity::Warning,
        ));
    }

    if metrics.repetitive_line_ratio_percent >= 15 {
        warnings.push(ConversionWarning::new(
            WarningCode::PdfPartialExtraction,
            format!(
                "repetitive lines detected ({}% of lines repeat); header/footer noise may remain",
                metrics.repetitive_line_ratio_percent
            ),
            WarningSeverity::Warning,
        ));
    }

    let boilerplate_removed =
        metrics.boilerplate_lines_removed + metrics.boilerplate_blocks_removed;
    if boilerplate_removed > 0 {
        let detail = match metrics.boilerplate_blocks_removed {
            0 => format!(
                "removed {boilerplate_removed} repetitive header/footer line(s) during post-processing"
            ),
            blocks => format!(
                "removed {boilerplate_removed} repetitive header/footer element(s) \
                 ({blocks} block(s), {} line(s))",
                metrics.boilerplate_lines_removed
            ),
        };
        warnings.push(ConversionWarning::new(
            WarningCode::PdfPartialExtraction,
            detail,
            WarningSeverity::Info,
        ));
    }

    if metrics.split_word_fixes > 0 {
        warnings.push(ConversionWarning::new(
            WarningCode::PdfPartialExtraction,
            format!(
                "rejoined {} PDF word-split artifact(s) (e.g. hyphenation gaps)",
                metrics.split_word_fixes
            ),
            WarningSeverity::Info,
        ));
    }

    warnings
}

fn convert_page_markers(text: &str) -> String {
    let re = Regex::new(r"(?m)^<!--\s*page\s+(\d+)\s*-->\s*$").unwrap();
    re.replace_all(text, "## Seite $1\n")
        .trim()
        .to_string()
}

fn normalize_boilerplate_line(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fold_char(ch: char) -> Option<char> {
    match ch {
        'ä' | 'Ä' => Some('a'),
        'ö' | 'Ö' => Some('o'),
        'ü' | 'Ü' => Some('u'),
        'ß' => Some('s'),
        c if c.is_ascii_digit() => None,
        c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
        _ => None,
    }
}

/// Fingerprint for fuzzy header/footer matching (ignores digits and punctuation).
fn fingerprint_line(line: &str) -> String {
    let norm = normalize_boilerplate_line(line);
    let mut out = String::with_capacity(norm.len());
    let mut pending_space = false;

    for ch in norm.chars() {
        if ch.is_ascii_digit() {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            if !out.ends_with('#') {
                out.push('#');
            }
            continue;
        }

        if let Some(folded) = fold_char(ch) {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(folded);
        } else if !out.is_empty() {
            pending_space = true;
        }
    }

    out
}

fn contact_marker_count(lower: &str) -> usize {
    [
        "info@itaricon",
        "www.itaricon",
        "tel.",
        "tel ",
        "+49",
        "fax",
        "iban",
        "bic/swift",
        "deutdedbche",
        "vobadess",
        "deutsche bank",
        "volksbank",
        "klassifizierung",
        "wiener platz",
        "angebot nr.",
        "vertraulich",
    ]
    .iter()
    .filter(|marker| lower.contains(*marker))
    .count()
}

/// Stable key for footer/contact combo lines (ignores optional Tel./Fax prefixes).
fn contact_dedupe_key(lower: &str) -> Option<String> {
    if contact_marker_count(lower) < 2 {
        return None;
    }

    let mut tokens = Vec::new();
    if lower.contains("klassifizierung") {
        tokens.push("klass");
    }
    if lower.contains("vertraulich") {
        tokens.push("vertraulich");
    }
    if lower.contains("info@itaricon") || lower.contains("mail info@") {
        tokens.push("email");
    }
    if lower.contains("www.itaricon") {
        tokens.push("web");
    }
    if lower.contains("iban") || lower.contains("de62") {
        tokens.push("iban");
    }
    if lower.contains("bic") || lower.contains("deutdedbche") || lower.contains("vobadess") {
        tokens.push("bic");
    }
    if lower.contains("deutsche bank") {
        tokens.push("db");
    }
    if lower.contains("volksbank") {
        tokens.push("vb");
    }
    if tokens.len() < 2 {
        return None;
    }
    tokens.sort_unstable();
    tokens.dedup();
    Some(tokens.join("+"))
}

fn header_block_fingerprint(line: &str) -> Option<String> {
    let lower = normalize_boilerplate_line(line).to_ascii_lowercase();
    if !lower.starts_with("angebot nr.") || !lower.contains("itaricon") {
        return None;
    }
    Some("angebot+itaricon".to_string())
}

fn boilerplate_dedupe_key(line: &str) -> String {
    if let Some(header) = header_block_fingerprint(line) {
        return format!("header:{header}");
    }
    let lower = normalize_boilerplate_line(line).to_ascii_lowercase();
    if let Some(contact) = contact_dedupe_key(&lower) {
        return format!("contact:{contact}");
    }
    format!("line:{}", fingerprint_line(line))
}

fn build_fingerprint_counts(lines: &[String]) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in lines {
        let fp = fingerprint_line(line);
        if fp.len() >= 10 {
            *counts.entry(fp).or_default() += 1;
        }
    }
    counts
}

fn repetition_threshold(line_count: usize) -> usize {
    line_count.clamp(8, 200) / 6
}

fn dedupe_boilerplate_lines(text: &str) -> (String, usize) {
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if lines.len() < 8 {
        return (text.to_string(), 0);
    }

    let exact_counts = exact_line_counts(&lines);
    let fingerprint_counts = build_fingerprint_counts(&lines);
    let threshold = repetition_threshold(lines.len());

    let mut kept = Vec::with_capacity(lines.len());
    let mut removed = 0usize;
    let mut seen_exact: HashSet<String> = HashSet::new();
    let mut seen_fingerprint: HashSet<String> = HashSet::new();

    for line in lines {
        if line.starts_with("## Seite ") {
            kept.push(line);
            continue;
        }

        let norm = normalize_boilerplate_line(&line);
        let fp = fingerprint_line(&line);

        let exact_boilerplate = norm.len() >= 18
            && exact_counts.get(&norm).copied().unwrap_or(0) >= threshold
            && is_scattered_boilerplate_candidate(&line);

        let fuzzy_boilerplate = fp.len() >= 16
            && fingerprint_counts.get(&fp).copied().unwrap_or(0) >= threshold
            && (is_scattered_boilerplate_candidate(&line) || is_boilerplate_fragment(&line));

        if exact_boilerplate {
            if seen_exact.contains(&norm) {
                removed += 1;
                continue;
            }
            seen_exact.insert(norm);
        } else if fuzzy_boilerplate {
            if seen_fingerprint.contains(&fp) {
                removed += 1;
                continue;
            }
            seen_fingerprint.insert(fp);
        }

        kept.push(line);
    }

    (kept.join("\n"), removed)
}

fn exact_line_counts(lines: &[String]) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in lines {
        let norm = normalize_boilerplate_line(line);
        if norm.len() >= 18 {
            *counts.entry(norm).or_default() += 1;
        }
    }
    counts
}

fn strip_per_page_margins(text: &str) -> (String, usize) {
    let page_re = Regex::new(r"(?m)^## Seite \d+\s*$").unwrap();
    let mut sections: Vec<(Option<String>, Vec<String>)> = Vec::new();
    let mut current_heading: Option<String> = None;
    let mut current_lines: Vec<String> = Vec::new();

    for line in text.lines() {
        if page_re.is_match(line) {
            if current_heading.is_some() || !current_lines.is_empty() {
                sections.push((current_heading.take(), current_lines));
                current_lines = Vec::new();
            }
            current_heading = Some(line.to_string());
        } else {
            current_lines.push(line.to_string());
        }
    }
    sections.push((current_heading, current_lines));

    let mut removed = 0usize;
    let mut out = Vec::new();

    for (heading, mut lines) in sections {
        if let Some(h) = heading {
            out.push(h);
            trim_margin_run(&mut lines, true, &mut removed);
            trim_margin_run(&mut lines, false, &mut removed);
        }
        out.extend(lines);
    }

    (out.join("\n"), removed)
}

fn trim_margin_run(lines: &mut Vec<String>, from_start: bool, removed: &mut usize) {
    loop {
        if lines.is_empty() {
            return;
        }
        let index = if from_start { 0 } else { lines.len() - 1 };
        if is_margin_line(&lines[index]) {
            lines.remove(index);
            *removed += 1;
        } else {
            return;
        }
    }
}

fn is_margin_line(line: &str) -> bool {
    is_scattered_boilerplate_candidate(line) || line.trim().is_empty()
}

/// Standalone contact/footer line (not prose that merely mentions the company).
fn is_scattered_boilerplate_candidate(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    if is_boilerplate_fragment(line) {
        return true;
    }

    let norm = normalize_boilerplate_line(line);
    let lower = norm.to_ascii_lowercase();

    if looks_like_page_number_line(&norm) {
        return true;
    }

    if lower.starts_with("klassifizierung") && norm.len() <= 32 {
        return true;
    }
    if lower == "vertraulich" {
        return true;
    }
    if lower.starts_with("vertraulich")
        && (lower.contains("bank") || lower.contains("bic") || lower.contains("iban"))
        && norm.len() < 200
    {
        return true;
    }
    if lower.contains("info@itaricon") {
        return true;
    }
    if lower.contains("deutdedbche") || lower.contains("vobadess") {
        return true;
    }
    if lower.starts_with("+49 ")
        && (lower.contains("deutsche bank") || lower.contains("bic") || lower.contains("fax"))
    {
        return true;
    }
    if lower.contains("bic/swift") && norm.len() < 140 {
        return true;
    }
    if (lower.starts_with("tel.") || lower.starts_with("fax")) && norm.len() < 220 {
        return true;
    }
    if lower.contains("www.itaricon") && norm.len() < 100 {
        return true;
    }
    if lower.contains("wiener platz") && norm.len() < 90 {
        return true;
    }
    if lower.starts_with("angebot nr.") && norm.len() < 100 {
        return true;
    }
    if (lower.contains("deutsche bank") || lower.contains("volksbank")) && norm.len() < 140 {
        return true;
    }
    if (lower.contains("geschäftsführung") || lower.contains("geschaeftsfuehrung"))
        && norm.len() < 90
    {
        return true;
    }

    if lower.starts_with("angebot nr.") && lower.contains("itaricon") && norm.len() < 220 {
        return !looks_like_prose_mention(&lower);
    }

    if contact_marker_count(&lower) >= 2 && norm.len() < 240 && !looks_like_prose_mention(&lower) {
        return true;
    }

    if lower.contains("itaricon") && norm.len() < 120 && looks_like_contact_header(&lower) {
        return !looks_like_prose_mention(&lower);
    }

    false
}

fn looks_like_contact_header(lower: &str) -> bool {
    lower.contains("tel")
        || lower.contains("fax")
        || lower.contains("e-mail")
        || lower.contains(" web")
        || lower.ends_with(" web")
        || lower.contains("gesellschaft")
        || lower.contains("integrationsberatung")
        || lower.contains("architektur")
}

fn looks_like_prose_mention(lower: &str) -> bool {
    [
        "nachfolgend",
        "gilt als",
        "wenn ",
        "wochen",
        "setzt voraus",
        "abnahmefähig",
        "abnahmefaehig",
        "dokumentiert",
        "überwacht",
        "ueberwacht",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn strip_scattered_boilerplate(text: &str) -> (String, usize) {
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if lines.len() < 6 {
        return (text.to_string(), 0);
    }

    let mut dedupe_counts: HashMap<String, usize> = HashMap::new();

    for line in &lines {
        if line.starts_with("## Seite ") || !is_scattered_boilerplate_candidate(line) {
            continue;
        }
        *dedupe_counts
            .entry(boilerplate_dedupe_key(line))
            .or_default() += 1;
    }

    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut kept = Vec::with_capacity(lines.len());
    let mut removed = 0usize;

    for line in lines {
        if line.starts_with("## Seite ") {
            kept.push(line);
            continue;
        }

        if !is_scattered_boilerplate_candidate(&line) {
            kept.push(line);
            continue;
        }

        let key = boilerplate_dedupe_key(&line);
        let repeats = dedupe_counts.get(&key).copied().unwrap_or(0) >= 2;

        if !repeats {
            kept.push(line);
            continue;
        }

        if seen_keys.contains(&key) {
            removed += 1;
            continue;
        }

        seen_keys.insert(key);
        kept.push(line);
    }

    (kept.join("\n"), removed)
}

fn strip_intrapage_boilerplate_runs(text: &str) -> (String, usize) {
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if lines.len() < 10 {
        return (text.to_string(), 0);
    }

    let mut run_fingerprints: HashMap<String, usize> = HashMap::new();
    let mut index = 0usize;
    while index < lines.len() {
        if let Some((run_len, run_fp)) = detect_scattered_boilerplate_run(&lines[index..]) {
            if run_len >= 3 {
                *run_fingerprints.entry(run_fp).or_default() += 1;
            }
            index += run_len;
        } else {
            index += 1;
        }
    }

    let mut seen_runs: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(lines.len());
    let mut removed_runs = 0usize;
    index = 0usize;

    while index < lines.len() {
        let line = &lines[index];
        if line.starts_with("## Seite ") {
            out.push(line.clone());
            index += 1;
            continue;
        }

        if let Some((run_len, run_fp)) = detect_scattered_boilerplate_run(&lines[index..]) {
            let repeats = run_fingerprints.get(&run_fp).copied().unwrap_or(0) >= 2;
            if run_len >= 3 && repeats && seen_runs.contains(&run_fp) {
                removed_runs += 1;
                index += run_len;
                continue;
            }
            if run_len >= 3 && repeats {
                seen_runs.insert(run_fp);
            }
            for line in &lines[index..index + run_len] {
                out.push(line.clone());
            }
            index += run_len;
            continue;
        }

        out.push(line.clone());
        index += 1;
    }

    (out.join("\n"), removed_runs)
}

fn detect_scattered_boilerplate_run(lines: &[String]) -> Option<(usize, String)> {
    if lines.is_empty() || lines[0].starts_with("## Seite ") {
        return None;
    }

    let first = lines[0].trim();
    if first.is_empty() || !is_scattered_boilerplate_candidate(&lines[0]) {
        return None;
    }

    let mut end = 0usize;
    let mut substantive = 0usize;
    let mut fingerprints = Vec::new();
    let mut blanks = 0usize;

    while end < lines.len().min(14) {
        let line = &lines[end];
        if line.starts_with("## Seite ") {
            break;
        }
        if line.trim().is_empty() {
            blanks += 1;
            if blanks > 1 {
                break;
            }
            end += 1;
            continue;
        }
        blanks = 0;
        if is_scattered_boilerplate_candidate(line) {
            let fp = fingerprint_line(line);
            if fp.len() >= 4 {
                substantive += 1;
            }
            fingerprints.push(fp);
            end += 1;
        } else {
            break;
        }
    }

    if substantive < 3 {
        return None;
    }

    Some((end, fingerprints.join("|")))
}

fn dedupe_boilerplate_blocks(text: &str) -> (String, usize) {
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if lines.len() < 12 {
        return (text.to_string(), 0);
    }

    let fingerprint_counts = build_fingerprint_counts(&lines);
    let threshold = repetition_threshold(lines.len()).saturating_sub(1).max(2);

    let mut seen_blocks: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(lines.len());
    let mut removed = 0usize;
    let mut index = 0usize;

    while index < lines.len() {
        if lines[index].starts_with("## Seite ") {
            out.push(lines[index].clone());
            index += 1;
            continue;
        }

        if let Some((block_len, block_fp)) =
            detect_boilerplate_block(&lines[index..], &fingerprint_counts, threshold)
        {
            if seen_blocks.contains(&block_fp) {
                removed += block_len;
                index += block_len;
                continue;
            }
            seen_blocks.insert(block_fp);
            for line in &lines[index..index + block_len] {
                out.push(line.clone());
            }
            index += block_len;
            continue;
        }

        out.push(lines[index].clone());
        index += 1;
    }

    (out.join("\n"), removed)
}

fn detect_boilerplate_block(
    lines: &[String],
    fingerprint_counts: &HashMap<String, usize>,
    threshold: usize,
) -> Option<(usize, String)> {
    if lines.is_empty() {
        return None;
    }

    let first = lines[0].trim();
    if first.is_empty() || first.starts_with("## Seite ") {
        return None;
    }

    if !line_is_block_candidate(&lines[0], fingerprint_counts, threshold) {
        return None;
    }

    let mut end = 0usize;
    let mut fingerprints = Vec::new();

    while end < lines.len().min(18) {
        let line = &lines[end];
        if line.starts_with("## Seite ") {
            break;
        }
        if line.trim().is_empty() {
            end += 1;
            continue;
        }
        if line_is_block_candidate(line, fingerprint_counts, threshold) {
            fingerprints.push(fingerprint_line(line));
            end += 1;
        } else {
            break;
        }
    }

    if fingerprints.is_empty() {
        return None;
    }

    let substantive = fingerprints.iter().filter(|fp| fp.len() >= 8).count();
    if substantive < 2 && fingerprints.iter().all(|fp| fp.len() < 28) {
        return None;
    }

    Some((end, fingerprints.join("|")))
}

fn line_is_block_candidate(
    line: &str,
    fingerprint_counts: &HashMap<String, usize>,
    threshold: usize,
) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return true;
    }
    if is_boilerplate_fragment(line) {
        return true;
    }

    let fp = fingerprint_line(line);
    if fp.len() < 8 {
        return false;
    }

    let frequent = fingerprint_counts.get(&fp).copied().unwrap_or(0) >= threshold;
    frequent && is_scattered_boilerplate_candidate(line)
}

fn is_boilerplate_fragment(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return true;
    }
    if matches!(trimmed, "-" | "Fax" | "IBAN" | "Web" | "Co.KG" | "Code") {
        return true;
    }
    if trimmed.eq_ignore_ascii_case("vertraulich")
        || trimmed.starts_with("- Code")
        || trimmed.contains("BIC/SWIFT - Code")
        || trimmed.contains("BIC/SWIFT - VOBADESS")
    {
        return true;
    }
    trimmed.len() <= 3
}

fn looks_like_page_number_line(line: &str) -> bool {
    static PAGE_FOOTER: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = PAGE_FOOTER.get_or_init(|| Regex::new(r"(?i)seite\s*\d+\s*/\s*\d+").unwrap());
    re.is_match(line)
}

fn repetitive_line_ratio(text: &str) -> u32 {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("## Seite "))
        .collect();
    if lines.is_empty() {
        return 0;
    }

    let mut exact_counts: HashMap<String, usize> = HashMap::new();
    let mut fingerprint_counts: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        let norm = normalize_boilerplate_line(line);
        if norm.len() >= 12 {
            *exact_counts.entry(norm).or_default() += 1;
        }
        let fp = fingerprint_line(line);
        if fp.len() >= 10 {
            *fingerprint_counts.entry(fp).or_default() += 1;
        }
    }

    let repeated: usize = lines
        .iter()
        .filter(|line| {
            let norm = normalize_boilerplate_line(line);
            let fp = fingerprint_line(line);
            (norm.len() >= 12 && exact_counts.get(&norm).copied().unwrap_or(0) > 1)
                || (fp.len() >= 10 && fingerprint_counts.get(&fp).copied().unwrap_or(0) > 1)
        })
        .count();

    ((repeated as f64 / lines.len() as f64) * 100.0).round() as u32
}

fn fix_split_words(text: &str) -> (String, usize) {
    let upper_split =
        Regex::new(r"(?u)\b([A-ZÄÖÜ]) ([a-zäöüß]{2,})\b").expect("upper split regex");
    let lower_split =
        Regex::new(r"(?u)\b([a-zäöüß]) ([a-zäöüß]{2,})\b").expect("lower split regex");

    let mut fixes = 0usize;
    let mut out = text.to_string();

    for _ in 0..8 {
        let (next, pass) = apply_split_regex(&out, &upper_split, |_| true);
        out = next;
        fixes += pass;
        if pass == 0 {
            break;
        }
    }

    for _ in 0..8 {
        let source = out.clone();
        let (next, pass) = apply_split_regex(&out, &lower_split, |start| {
            if start == 0 {
                return true;
            }
            !matches!(
                source.as_bytes().get(start.wrapping_sub(1)),
                Some(b'-') | Some(b'/')
            )
        });
        out = next;
        fixes += pass;
        if pass == 0 {
            break;
        }
    }

    (out, fixes)
}

fn apply_split_regex(
    text: &str,
    re: &Regex,
    allow: impl Fn(usize) -> bool,
) -> (String, usize) {
    let mut fixes = 0usize;
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;

    for caps in re.captures_iter(text) {
        let m = caps.get(0).expect("full match");
        if !allow(m.start()) {
            continue;
        }
        out.push_str(&text[last..m.start()]);
        out.push_str(&caps[1]);
        out.push_str(&caps[2]);
        last = m.end();
        fixes += 1;
    }

    out.push_str(&text[last..]);
    (out, fixes)
}

fn collapse_blank_lines(text: &str, max_run: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank_run = 0usize;

    for line in text.lines() {
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run <= max_run {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(line);
            out.push('\n');
        }
    }

    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn llm_render_options_use_aggressive_cleanup() {
        let options = llm_render_options();
        let cleanup = options.cleanup.expect("cleanup enabled");
        let aggressive =
            unpdf::render::CleanupOptions::from_preset(unpdf::render::CleanupPreset::Aggressive);
        assert_eq!(cleanup.fix_hyphenation, aggressive.fix_hyphenation);
        assert_eq!(cleanup.remove_headers_footers, aggressive.remove_headers_footers);
        assert_eq!(options.table_fallback, TableFallback::Html);
        assert_eq!(options.page_markers, PageMarkerStyle::Comment);
    }

    #[test]
    fn converts_page_markers_to_headings() {
        let input = "<!-- page 1 -->\nHello\n\n<!-- page 2 -->\nWorld";
        let result = postprocess_pdf_markdown(input);
        assert!(result.text.contains("## Seite 1"));
        assert!(result.text.contains("## Seite 2"));
    }

    #[test]
    fn fingerprint_ignores_page_number_digits() {
        let a = fingerprint_line("Seite 1/ 17 Geschäftsführung Daniel Kunze");
        let b = fingerprint_line("Seite 9/ 17 Geschäftsführung Daniel Kunze");
        assert_eq!(a, b);
    }

    #[test]
    fn dedupes_repeated_contact_lines() {
        let block = "Angebot Nr. 800002531 ITARICON Tel. Gesellschaft für IT";
        let input = format!(
            "{block}\nSeite 1/ 17\nInhalt A.\n{block}\nSeite 2/ 17\nInhalt B.\n{block}\nSeite 3/ 17\nInhalt C."
        );
        let result = postprocess_pdf_markdown(&input);
        assert!(result.metrics.boilerplate_lines_removed > 0);
        assert_eq!(result.text.matches(block).count(), 1);
        assert!(result.text.contains("Inhalt A."));
        assert!(result.text.contains("Inhalt C."));
    }

    #[test]
    fn dedupes_fuzzy_header_variants() {
        let a = "Angebot Nr. 800002531 ITARICON Tel. Gesellschaft für IT - Architektur";
        let b = "Angebot Nr. 800002531 ITARICON Tel. Gesellschaft für IT  -  Architektur";
        let input = format!(
            "## Seite 1\n{a}\nFax\nInhalt.\n## Seite 2\n{b}\nFax\nMehr Inhalt."
        );
        let result = postprocess_pdf_markdown(&input);
        assert!(
            result.metrics.boilerplate_lines_removed > 0
                || result.metrics.boilerplate_blocks_removed > 0
        );
        assert!(result.text.contains("Mehr Inhalt."));
    }

    #[test]
    fn strips_repeated_page_header_margins() {
        let header = "Angebot Nr. 800002531 ITARICON Tel. Gesellschaft für IT";
        let mut input = String::from("## Seite 1\n");
        input.push_str(header);
        input.push_str("\nKlassifizierung: vertraulich\nInhalt Seite 1.\n");
        for page in 2..=5 {
            input.push_str(&format!("## Seite {page}\n{header}\nKlassifizierung: vertraulich\nInhalt Seite {page}.\n"));
        }
        let result = postprocess_pdf_markdown(&input);
        assert!(result.metrics.boilerplate_lines_removed > 0);
        assert!(
            result.text.matches(header).count() <= 1,
            "header should appear at most once: {}",
            result.text.matches(header).count()
        );
        assert!(result.text.contains("Inhalt Seite 5."));
    }

    #[test]
    fn strips_scattered_contact_block_in_page_middle() {
        let contact = "Klassifizierung:\n\n+49 351 48 50 78 0 Deutsche Bank AG BIC/SWIFT\nDEUTDEDBCHE\ninfo@itaricon.de\nIBAN\nwww.itaricon.de DE62 8707 0024 0514 7228 00";
        let input = format!(
            "## Seite 1\n{contact}\nHaupttext A.\n## Seite 2\nEinleitung zum Projekt.\n{contact}\nHaupttext B.\n## Seite 3\n{contact}\nHaupttext C."
        );
        let result = postprocess_pdf_markdown(&input);
        assert!(
            result.metrics.boilerplate_lines_removed > 0
                || result.metrics.boilerplate_blocks_removed > 0,
            "expected scattered boilerplate removal"
        );
        assert_eq!(result.text.matches("info@itaricon.de").count(), 1);
        assert!(result.text.contains("Einleitung zum Projekt."));
        assert!(result.text.contains("Haupttext C."));
        assert!(
            !result.text.contains("die ITARICON GmbH nachfolgend"),
            "prose mentioning company should not be required in this fixture"
        );
    }

    #[test]
    fn dedupes_long_combo_contact_line_variants() {
        let short = "E-Mail info@itaricon.de Web www.itaricon.de DE62 8707 0024 0514 7228 00";
        let long = "Tel. +49 351 48 50 78 0 Fax +49 351 48 50 78 13 E-Mail info@itaricon.de Web www.itaricon.de DE62 8707 0024 0514 7228 00";
        let alt = "- Mail info@itaricon.de Web www.itaricon.de DE62 8707 0024 0514 7228 00";
        let header_short = "Angebot Nr. 800002531 ITARICON Tel. Gesellschaft für IT - Architektur";
        let header_long =
            "Angebot Nr. 800002531 ITARICON Gesellschaft für IT - Architektur und Integrationsberatung mbH Wiener Platz 9 01069 Dresden";
        let input = format!(
            "## Seite 1\nEinleitung.\n{short}\nInhalt A.\n## Seite 2\n{long}\nInhalt B.\n## Seite 3\n{alt}\nInhalt Zwischen.\n## Seite 4\nAbschnitt.\n{header_short}\nInhalt C.\n## Seite 5\n{header_long}\nInhalt D."
        );
        let result = postprocess_pdf_markdown(&input);
        assert_eq!(result.text.matches(short).count(), 1);
        assert_eq!(result.text.matches(long).count(), 0);
        assert_eq!(result.text.matches(alt).count(), 0);
        assert_eq!(result.text.matches(header_short).count(), 1);
        assert_eq!(result.text.matches(header_long).count(), 0);
        assert!(result.text.contains("Inhalt D."));
    }

    #[test]
    fn keeps_prose_mentioning_company() {
        let contact = "Klassifizierung:\ninfo@itaricon.de\nIBAN";
        let prose = "die ITARICON GmbH nachfolgend als Auftragnehmer";
        let input = format!(
            "## Seite 1\n{contact}\n{prose}\n## Seite 2\n{contact}\n{prose}"
        );
        let result = postprocess_pdf_markdown(&input);
        assert_eq!(result.text.matches(prose).count(), 2);
    }

    #[test]
    fn dedupes_repeated_boilerplate_blocks() {
        let block =
            "Klassifizierung: vertraulich\nAngebot Nr. 800002531 ITARICON Tel.\nFax\ninfo@itaricon.de";
        let input = format!(
            "## Seite 1\n{block}\nHaupttext A.\n## Seite 2\n{block}\nHaupttext B."
        );
        let (text, removed) = dedupe_boilerplate_blocks(&input);
        assert!(removed > 0, "expected duplicate block removal");
        assert!(text.contains("Haupttext A."));
        assert!(text.contains("Haupttext B."));
        assert_eq!(text.matches("info@itaricon.de").count(), 1);
    }

    #[test]
    fn fixes_uppercase_word_splits() {
        let (fixed, fixes) = fix_split_words("A ngebot zur Migration");
        assert!(fixes > 0);
        assert!(fixed.contains("Angebot"));
    }

    #[test]
    fn quality_warnings_for_repetition() {
        let metrics = PostprocessMetrics {
            repetitive_line_ratio_percent: 20,
            ..Default::default()
        };
        let warnings = pdf_quality_warnings(None, &metrics);
        assert!(warnings.iter().any(|w| w.severity == WarningSeverity::Warning));
    }
}
