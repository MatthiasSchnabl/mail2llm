//! Limited HTML fragment → Markdown conversion for mail bodies (P5b).
//!
//! Supports common inline/block tags in typical mail HTML. Not a full HTML renderer:
//! no CSS; tables are flattened to key/value lines or pipe-separated rows, and unknown
//! tags contribute text content only.

use std::collections::HashMap;

use crate::render_context::ImageRefMap;

/// Converts an HTML mail body fragment to readable Markdown-ish text.
///
/// Returns `None` when no meaningful text could be extracted (e.g. empty after stripping).
pub fn html_to_markdown(html: &str) -> Option<String> {
    html_to_markdown_with_refs(html, &ImageRefMap::default())
}

/// Like [`html_to_markdown`] but resolves `cid:` / `src` image references via `image_refs`.
pub fn html_to_markdown_with_refs(html: &str, image_refs: &ImageRefMap) -> Option<String> {
    let converter = HtmlConverter::new(html, image_refs);
    let md = converter.convert();
    let trimmed = md.trim();
    if trimmed.is_empty() {
        let plain = strip_tags_to_text(html);
        let plain = plain.trim();
        if plain.is_empty() {
            return None;
        }
        return Some(plain.to_owned());
    }
    Some(normalize_output(&md))
}

fn normalize_output(text: &str) -> String {
    let mut out = String::new();
    let mut prev_blank = false;
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            if !prev_blank && !out.is_empty() {
                out.push('\n');
                prev_blank = true;
            }
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
            if prev_blank {
                out.push('\n');
            }
        }
        out.push_str(line);
        prev_blank = false;
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn strip_tags_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out)
}

struct HtmlConverter<'a> {
    input: &'a str,
    pos: usize,
    stack: Vec<ActiveTag>,
    out: String,
    pending_block_break: bool,
    image_refs: &'a ImageRefMap,
    table: TableState,
}

#[derive(Default)]
struct TableState {
    in_table: bool,
    in_cell: bool,
    row_cells: Vec<String>,
    cell_buf: String,
    last_emitted_row: Option<String>,
}

#[derive(Clone)]
enum ActiveTag {
    Bold,
    Italic,
    Underline,
    Link(String),
    Block,
}

impl<'a> HtmlConverter<'a> {
    fn new(input: &'a str, image_refs: &'a ImageRefMap) -> Self {
        Self {
            input,
            pos: 0,
            stack: Vec::new(),
            out: String::new(),
            pending_block_break: false,
            image_refs,
            table: TableState::default(),
        }
    }

    fn convert(mut self) -> String {
        while self.pos < self.input.len() {
            if let Some(ch) = self.peek_char() {
                if ch == '<' {
                    self.parse_markup();
                    continue;
                }
            }
            self.read_text();
        }
        self.out
    }

    fn parse_markup(&mut self) {
        if self.starts_with("<!--") {
            self.skip_until("-->");
            return;
        }
        if self.starts_with("<![CDATA[") {
            self.skip_until("]]>");
            return;
        }

        self.consume_char(); // '<'
        let closing = self.peek_char() == Some('/');
        if closing {
            self.consume_char();
        }

        let tag_name = self.read_tag_name();
        if tag_name.is_empty() {
            self.skip_to('>');
            if self.peek_char() == Some('>') {
                self.consume_char();
            }
            return;
        }

        let attrs = self.read_attributes();
        let self_closing = self.consume_optional('/') || is_void_tag(&tag_name);
        if self.peek_char() == Some('>') {
            self.consume_char();
        }

        let tag = tag_name.to_ascii_lowercase();

        if is_skip_tag(&tag) {
            if !self_closing && !closing {
                self.skip_until_close_tag(&tag);
            }
            return;
        }

        if closing {
            self.close_tag(&tag);
            return;
        }

        if self_closing {
            self.handle_void_tag(&tag, &attrs);
            return;
        }

        self.open_tag(&tag, &attrs);
    }

    fn open_tag(&mut self, tag: &str, attrs: &HashMap<String, String>) {
        match tag {
            "table" => {
                self.table.in_table = true;
                self.table.last_emitted_row = None;
            }
            "tr" => {
                self.flush_table_row();
            }
            "td" | "th" => {
                self.table.in_cell = true;
                self.table.cell_buf.clear();
            }
            "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "blockquote"
            | "pre" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" => {
                self.ensure_block_break();
                self.stack.push(ActiveTag::Block);
            }
            "br" => self.emit_line_break(),
            "hr" => {
                self.ensure_block_break();
                self.out.push_str("---\n");
            }
            "strong" | "b" => self.stack.push(ActiveTag::Bold),
            "em" | "i" => self.stack.push(ActiveTag::Italic),
            "u" => self.stack.push(ActiveTag::Underline),
            "a" => {
                let href = attrs
                    .get("href")
                    .cloned()
                    .filter(|h| !h.is_empty())
                    .unwrap_or_default();
                self.stack.push(ActiveTag::Link(href));
            }
            _ => {}
        }
    }

    fn close_tag(&mut self, tag: &str) {
        match tag {
            "table" => {
                self.flush_table_row();
                self.table.in_table = false;
                self.table.last_emitted_row = None;
                self.pending_block_break = true;
            }
            "tr" => {
                self.flush_table_row();
                self.pending_block_break = true;
            }
            "td" | "th" => {
                let cell = self.table.cell_buf.trim().to_owned();
                if !cell.is_empty() {
                    self.table.row_cells.push(cell);
                }
                self.table.cell_buf.clear();
                self.table.in_cell = false;
            }
            "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "blockquote"
            | "pre" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" => {
                if let Some(pos) = self
                    .stack
                    .iter()
                    .rposition(|t| matches!(t, ActiveTag::Block))
                {
                    self.stack.truncate(pos);
                }
                self.pending_block_break = true;
            }
            "strong" | "b" => self.pop_tag(ActiveTag::Bold),
            "em" | "i" => self.pop_tag(ActiveTag::Italic),
            "u" => self.pop_tag(ActiveTag::Underline),
            "a" => {
                if let Some(pos) = self
                    .stack
                    .iter()
                    .rposition(|t| matches!(t, ActiveTag::Link(_)))
                {
                    self.stack.truncate(pos);
                }
            }
            _ => {}
        }
    }

    fn handle_void_tag(&mut self, tag: &str, attrs: &HashMap<String, String>) {
        match tag {
            "br" => self.emit_line_break(),
            "hr" => {
                self.ensure_block_break();
                self.out.push_str("---\n");
            }
            "img" => {
                let alt = attrs
                    .get("alt")
                    .filter(|a| !a.is_empty())
                    .map(String::as_str)
                    .unwrap_or("image");
                if let Some(src) = attrs.get("src").filter(|s| !s.is_empty()) {
                    if let Some(href) = self.image_refs.get(src) {
                        self.emit_text(&format!("![{alt}]({href})"));
                        return;
                    }
                }
                self.emit_text(&format!("[{alt}]"));
            }
            _ => {}
        }
    }

    fn pop_tag(&mut self, kind: ActiveTag) {
        let matches_kind = |t: &ActiveTag| {
            matches!(
                (&kind, t),
                (ActiveTag::Bold, ActiveTag::Bold)
                    | (ActiveTag::Italic, ActiveTag::Italic)
                    | (ActiveTag::Underline, ActiveTag::Underline)
            )
        };
        if let Some(pos) = self.stack.iter().rposition(matches_kind) {
            self.stack.truncate(pos);
        }
    }

    fn read_text(&mut self) {
        let start = self.pos;
        while self.pos < self.input.len() {
            if self.peek_char() == Some('<') {
                break;
            }
            self.consume_char();
        }
        if start < self.pos {
            let raw = &self.input[start..self.pos];
            let decoded = decode_entities(raw);
            let collapsed = collapse_inline_whitespace(&decoded);
            if !collapsed.is_empty() {
                self.emit_text(&collapsed);
            }
        }
    }

    fn flush_table_row(&mut self) {
        if self.table.row_cells.is_empty() {
            return;
        }
        let cells: Vec<String> = self
            .table
            .row_cells
            .iter()
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
            .map(str::to_owned)
            .collect();
        self.table.row_cells.clear();
        if cells.is_empty() {
            return;
        }

        let line = format_table_row(&cells);
        if self.table.last_emitted_row.as_deref() == Some(line.as_str()) {
            return;
        }
        self.table.last_emitted_row = Some(line.clone());
        self.ensure_block_break();
        self.out.push_str(&line);
        self.out.push('\n');
        self.pending_block_break = true;
    }

    fn append_cell_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if !self.table.cell_buf.is_empty()
            && !self.table.cell_buf.ends_with(' ')
            && !text.starts_with(|c: char| c.is_ascii_punctuation() && c != '(')
        {
            self.table.cell_buf.push(' ');
        }
        let formatted = apply_inline_formatting(text, &self.stack);
        self.table.cell_buf.push_str(&formatted);
    }

    fn emit_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.table.in_cell {
            self.append_cell_text(text);
            return;
        }
        if self.pending_block_break && !self.out.is_empty() && !self.out.ends_with("\n\n") {
            if !self.out.ends_with('\n') {
                self.out.push('\n');
            }
            self.out.push('\n');
        }
        self.pending_block_break = false;

        let needs_leading_space = !self.out.is_empty()
            && !self.out.ends_with('\n')
            && !self.out.ends_with(' ')
            && !text.starts_with(|c: char| c.is_ascii_punctuation() && c != '(');

        if needs_leading_space {
            self.out.push(' ');
        }

        let formatted = apply_inline_formatting(text, &self.stack);
        self.out.push_str(&formatted);
    }

    fn emit_line_break(&mut self) {
        self.pending_block_break = false;
        if self.out.is_empty() {
            return;
        }
        if !self.out.ends_with('\n') {
            self.out.push('\n');
        }
    }

    fn ensure_block_break(&mut self) {
        if self.out.is_empty() {
            return;
        }
        if !self.out.ends_with('\n') {
            self.out.push('\n');
        }
        self.pending_block_break = true;
    }

    fn skip_until_close_tag(&mut self, tag: &str) {
        let close = format!("</{tag}");
        let close_upper = format!("</{}", tag.to_ascii_uppercase());
        loop {
            if self.pos >= self.input.len() {
                break;
            }
            if self.starts_with(&close) || self.starts_with(&close_upper) {
                self.skip_to('>');
                if self.peek_char() == Some('>') {
                    self.consume_char();
                }
                break;
            }
            if self.peek_char() == Some('<') {
                self.parse_markup();
            } else {
                self.consume_char();
            }
        }
    }

    fn skip_until(&mut self, needle: &str) {
        if let Some(idx) = self.rest().find(needle) {
            self.pos += idx + needle.len();
        } else {
            self.pos = self.input.len();
        }
    }

    fn skip_to(&mut self, ch: char) {
        while self.pos < self.input.len() {
            if self.peek_char() == Some(ch) {
                return;
            }
            self.consume_char();
        }
    }

    fn read_tag_name(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.input.len() {
            let ch = self.peek_char().unwrap();
            if ch.is_ascii_alphanumeric() || ch == '-' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        self.input[start..self.pos].to_owned()
    }

    fn read_attributes(&mut self) -> HashMap<String, String> {
        let mut attrs = HashMap::new();
        loop {
            self.skip_whitespace();
            if self.pos >= self.input.len() {
                break;
            }
            let ch = self.peek_char().unwrap();
            if ch == '>' || ch == '/' {
                break;
            }
            let name = self.read_attribute_name();
            if name.is_empty() {
                break;
            }
            self.skip_whitespace();
            let value = if self.peek_char() == Some('=') {
                self.consume_char();
                self.read_attribute_value()
            } else {
                String::new()
            };
            attrs.insert(name.to_ascii_lowercase(), value);
        }
        attrs
    }

    fn read_attribute_name(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.input.len() {
            let ch = self.peek_char().unwrap();
            if ch.is_ascii_alphanumeric() || matches!(ch, ':' | '-' | '_') {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        self.input[start..self.pos].to_owned()
    }

    fn read_attribute_value(&mut self) -> String {
        self.skip_whitespace();
        match self.peek_char() {
            Some('"') | Some('\'') => {
                let quote = self.consume_char().unwrap();
                let start = self.pos;
                while self.pos < self.input.len() && self.peek_char() != Some(quote) {
                    self.consume_char();
                }
                let value = self.input[start..self.pos].to_owned();
                if self.peek_char() == Some(quote) {
                    self.consume_char();
                }
                decode_entities(&value)
            }
            _ => {
                let start = self.pos;
                while self.pos < self.input.len() {
                    let ch = self.peek_char().unwrap();
                    if ch.is_whitespace() || ch == '>' {
                        break;
                    }
                    self.consume_char();
                }
                decode_entities(&self.input[start..self.pos])
            }
        }
    }

    fn skip_whitespace(&mut self) {
        while self.pos < self.input.len() {
            if let Some(ch) = self.peek_char() {
                if ch.is_whitespace() {
                    self.pos += ch.len_utf8();
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    fn rest(&self) -> &str {
        if self.input.is_char_boundary(self.pos) {
            &self.input[self.pos..]
        } else {
            let boundary = self.input[..self.pos].char_indices().next_back().map(|(i, _)| i);
            boundary.map_or("", |i| &self.input[i..])
        }
    }

    fn starts_with(&self, needle: &str) -> bool {
        self.rest().starts_with(needle)
    }

    fn peek_char(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn consume_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn consume_optional(&mut self, ch: char) -> bool {
        if self.peek_char() == Some(ch) {
            self.consume_char();
            true
        } else {
            false
        }
    }
}

fn format_table_row(cells: &[String]) -> String {
    if cells.len() > 1 && cells.windows(2).all(|w| w[0] == w[1]) {
        return cells[0].clone();
    }
    if cells.len() == 2 {
        return format_key_value_row(&cells[0], &cells[1]);
    }
    cells.join(" | ")
}

fn format_key_value_row(label: &str, value: &str) -> String {
    let label = label.trim().trim_end_matches(':');
    if label.is_empty() {
        return value.to_owned();
    }
    format!("**{label}**: {value}")
}

fn apply_inline_formatting(text: &str, stack: &[ActiveTag]) -> String {
    let mut result = text.to_owned();
    for tag in stack.iter().rev() {
        result = match tag {
            ActiveTag::Bold => format!("**{result}**"),
            ActiveTag::Italic => format!("*{result}*"),
            ActiveTag::Underline => format!("⟦style underline⟧{result}⟦/style⟧"),
            ActiveTag::Link(href) if !href.is_empty() => format!("[{result}]({href})"),
            ActiveTag::Link(_) => result,
            ActiveTag::Block => result,
        };
    }
    result
}

fn collapse_inline_whitespace(text: &str) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out
}

fn decode_entities(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            let mut entity = String::from('&');
            while let Some(&next) = chars.peek() {
                if next == ';' || entity.len() > 12 {
                    entity.push(chars.next().unwrap());
                    break;
                }
                if next.is_alphanumeric() || next == '#' {
                    entity.push(chars.next().unwrap());
                } else {
                    break;
                }
            }
            if let Some(decoded) = decode_entity(&entity) {
                out.push_str(&decoded);
            } else {
                out.push_str(&entity);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn decode_entity(entity: &str) -> Option<String> {
    let inner = entity.strip_prefix('&')?.strip_suffix(';')?;
    match inner {
        "nbsp" | "#160" => Some(" ".into()),
        "amp" => Some("&".into()),
        "lt" => Some("<".into()),
        "gt" => Some(">".into()),
        "quot" => Some("\"".into()),
        "apos" => Some("'".into()),
        _ if inner.starts_with("#x") || inner.starts_with("#X") => {
            u32::from_str_radix(&inner[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
        }
        _ if inner.starts_with('#') => inner[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string()),
        _ => None,
    }
}

fn is_void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn is_skip_tag(tag: &str) -> bool {
    matches!(
        tag,
        "script" | "style" | "head" | "title" | "meta" | "link" | "noscript"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_becomes_readable_text() {
        let md = html_to_markdown("<p>Hello world</p>").unwrap();
        assert!(md.contains("Hello world"));
        assert!(!md.contains("<p>"));
    }

    #[test]
    fn strong_and_b_bold() {
        assert!(html_to_markdown("<strong>bold</strong>")
            .unwrap()
            .contains("**bold**"));
        assert!(html_to_markdown("<b>bold</b>")
            .unwrap()
            .contains("**bold**"));
    }

    #[test]
    fn em_and_i_italic() {
        assert!(html_to_markdown("<em>italic</em>")
            .unwrap()
            .contains("*italic*"));
        assert!(html_to_markdown("<i>italic</i>")
            .unwrap()
            .contains("*italic*"));
    }

    #[test]
    fn br_inserts_line_break() {
        let md = html_to_markdown("line1<br>line2").unwrap();
        assert!(md.contains("line1\nline2"));
    }

    #[test]
    fn anchor_becomes_markdown_link() {
        let md = html_to_markdown(r#"<a href="https://example.com">Example</a>"#).unwrap();
        assert!(md.contains("[Example](https://example.com)"));
    }

    #[test]
    fn underline_uses_style_annotation() {
        let md = html_to_markdown("<u>under</u>").unwrap();
        assert!(md.contains("⟦style underline⟧"));
        assert!(md.contains("under"));
        assert!(md.contains("⟦/style⟧"));
    }

    #[test]
    fn strips_script_content() {
        let md = html_to_markdown("<p>ok</p><script>alert(1)</script>").unwrap();
        assert!(md.contains("ok"));
        assert!(!md.contains("alert"));
    }

    #[test]
    fn handles_utf8_in_html_body() {
        let md = html_to_markdown("<p>Bestellbestätigung für München</p>").unwrap();
        assert!(md.contains("Bestellbestätigung"));
        assert!(md.contains("München"));
    }

    #[test]
    fn table_two_column_becomes_key_value() {
        let md = html_to_markdown(
            "<table><tr><td>Order</td><td>12345</td></tr></table>",
        )
        .unwrap();
        assert!(md.contains("**Order**: 12345"));
    }

    #[test]
    fn table_dedupes_identical_cells_in_row() {
        let md = html_to_markdown(
            "<table><tr><td>Total</td><td>Total</td></tr></table>",
        )
        .unwrap();
        assert!(md.contains("Total"));
        assert!(!md.contains("Total | Total"));
    }

    #[test]
    fn table_skips_consecutive_duplicate_rows() {
        let md = html_to_markdown(
            "<table>\
             <tr><td>A</td><td>1</td></tr>\
             <tr><td>A</td><td>1</td></tr>\
             <tr><td>B</td><td>2</td></tr>\
             </table>",
        )
        .unwrap();
        assert_eq!(md.matches("**A**: 1").count(), 1);
        assert!(md.contains("**B**: 2"));
    }

    #[test]
    fn img_uses_asset_ref_when_available() {
        use crate::render_context::ImageRefMap;

        let map = ImageRefMap::from_pairs(&[("logo@cid", "mail.assets/logo.png")]);
        let md = html_to_markdown_with_refs(
            r#"<img src="cid:logo@cid" alt="Logo">"#,
            &map,
        )
        .unwrap();
        assert!(md.contains("![Logo](mail.assets/logo.png)"));
    }
}
