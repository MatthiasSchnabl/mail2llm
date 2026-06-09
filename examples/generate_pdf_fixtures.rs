//! Generates synthetic PDF fixtures under `tests/fixtures/pdf/`.
//!
//! Run: `cargo run --example generate_pdf_fixtures`

use std::fs;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("pdf");
    fs::create_dir_all(&out_dir).expect("create fixture dir");

    write_text_pdf(
        &out_dir.join("plain_text.pdf"),
        "mail2llm PDF fixture: plain text.",
        &[
            "Deutsch: Umlaute ae oe ue ss.",
            "English body for LLM ingestion.",
        ],
    );
    write_text_pdf(
        &out_dir.join("headings_lists.pdf"),
        "Heading One",
        &[
            "Heading Two",
            "- First bullet item",
            "- Second bullet item",
            "- Third bullet item",
        ],
    );
    write_table_pdf(&out_dir.join("table.pdf"));
    write_scanned_empty(&out_dir.join("scanned_empty.pdf"));

    println!("Wrote PDF fixtures to {}", out_dir.display());
}

fn write_text_pdf(path: &PathBuf, first_line: &str, extra_lines: &[&str]) {
    let mut content = String::from("BT /F1 12 Tf 72 720 Td ");
    content.push_str(&pdf_text_show(first_line));
    content.push_str(" Tj ");
    let mut y = 700.0;
    for line in extra_lines {
        content.push_str(&format!("0 -{:.0} Td ", 720.0 - y));
        y -= 20.0;
        content.push_str(&pdf_text_show(line));
        content.push_str(" Tj ");
    }
    content.push_str("ET");
    let pdf = build_pdf(&content);
    fs::write(path, pdf).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
}

fn write_scanned_empty(path: &PathBuf) {
    let content = "q 0.85 0.85 0.85 rg 72 500 400 120 re f Q";
    let pdf = build_pdf(content);
    fs::write(path, pdf).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
}

fn write_table_pdf(path: &PathBuf) {
    let rows = [["A1", "B1", "C1"], ["A2", "B2", "C2"], ["A3", "B3", "C3"]];
    let mut content = String::from("BT /F1 11 Tf ");
    for (row_index, row) in rows.iter().enumerate() {
        if row_index > 0 {
            content.push_str("0 -24 Td ");
        }
        let y = 720.0 - (row_index as f64 * 24.0);
        for (col_index, cell) in row.iter().enumerate() {
            let x = 72.0 + (col_index as f64 * 80.0);
            content.push_str(&format!("{x:.0} {y:.0} Td "));
            content.push_str(&pdf_text_show(cell));
            content.push_str(" Tj ");
        }
    }
    content.push_str("ET");
    let pdf = build_pdf(&content);
    fs::write(path, pdf).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
}

fn pdf_text_show(text: &str) -> String {
    let escaped = escape_pdf_string(text);
    format!("({escaped})")
}

fn escape_pdf_string(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}

fn build_pdf(content_stream: &str) -> Vec<u8> {
    let mut pdf = String::new();
    pdf.push_str("%PDF-1.4\n");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        &format!("<< /Length {} >>\nstream\n{content_stream}\nendstream", content_stream.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    let mut offsets = vec![0usize];
    for (i, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{body}\nendobj\n", i + 1));
    }
    let xref_start = pdf.len();
    pdf.push_str("xref\n");
    pdf.push_str(&format!("0 {}\n", objects.len() + 1));
    pdf.push_str("0000000000 65535 f \n");
    for offset in offsets.iter().skip(1) {
        pdf.push_str(&format!("{:010} 00000 n \n", offset));
    }
    pdf.push_str("trailer\n");
    pdf.push_str(&format!("<< /Size {} /Root 1 0 R >>\n", objects.len() + 1));
    pdf.push_str("startxref\n");
    pdf.push_str(&xref_start.to_string());
    pdf.push('\n');
    pdf.push_str("%%EOF\n");
    pdf.into_bytes()
}
