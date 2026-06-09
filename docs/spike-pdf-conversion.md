# Spike-Plan: PDF → Markdown/HTML (P11-Vorstudie)

**Status:** durchgeführt (Branch `spike/pdf-conversion`, 2026-06-09)  
**Zeitbox:** 1,5–2 Arbeitstage  
**Ziel:** Technische Machbarkeit unter echten Bedingungen prüfen — **kein** Merge in `master` ohne Go-Entscheid  
**Basis:** Architektur in [`concept.md`](concept.md), bestehende Pipeline in [`src/cli.rs`](../src/cli.rs)

---

## 1. Spike-Ziel und Nicht-Ziele

### Ziel (was der Spike beweisen soll)

1. Ein **textbasiertes PDF** lässt sich lokal (ohne Cloud/OCR) in **lesbares Markdown** konvertieren.
2. Daraus lässt sich eine **einfache HTML-Hülle** erzeugen (Metadaten + Body, analog Mail-HTML).
3. Die Integration in mail2llm ist **architektonisch sauber** skizierbar (ohne `NormalizedMessage` zu verbiegen).
4. **Gescannte PDFs** werden erkannt und erzeugen eine **Warning**, keinen Crash.

### Nicht-Ziele des Spikes

- Kein OCR, kein VLM, keine Cloud-API
- Keine PDF-Anhänge aus Mails (kommt in Phase PDF-1)
- Kein interaktiver Assistent / keine CLI-Flag-Finalisierung
- Keine insta-Snapshot-Regression für PDF (nur manueller Smoke + 2–3 Unit-Tests)
- Kein Release, keine Versionsbumps

---

## 2. Scope-Entscheidung (fest für den Spike)

**Priorität 1: Standalone `.pdf` im Input-Ordner**

```text
Program\local_samples\vertrag.pdf
  → local_out\vertrag.md
  → local_out\vertrag.html
  → local_out\vertrag.manifest.json   (optional im Spike)
```

**Begründung:** Geringster Eingriff in die Mail-Pipeline; PDF-Anhänge können später die gleiche Parser-Funktion wiederverwenden.

**Priorität 2 (nach Spike):** `--convert-pdf-attachments` für bereits extrahierte Bytes in `{mail}.assets/`.

---

## 3. Architektur-Skizze

### 3.1 Neues Dokumentmodell (nicht `NormalizedMessage` erweitern)

```text
NormalizedDocument
├── source_path: PathBuf
├── source_format: DocumentFormat::Pdf
├── title: Option<String>
├── author: Option<String>
├── created: Option<String>
├── page_count: Option<u32>
├── selected_body: DocumentBody          // Markdown-String
├── extracted_images: Vec<ExtractedImage> // optional im Spike
└── warnings: Vec<ConversionWarning>
```

Mail-Felder (`from`, `to`, `message_id`) bleiben unangetastet.

### 3.2 Pipeline (parallel zur Mail-Pipeline)

```text
Input (.pdf)
  → scanner (MailFileKind::Pdf ODER neuer ScanFileKind)
  → parser_pdf.rs
  → NormalizedDocument
  → render_document_md.rs / render_document_html.rs
  → Manifest (Wiederverwendung serde-Struktur, angepasstes Schema)
```

### 3.3 Geplante Dateien (Spike = Prototyp-Branch)

| Datei | Rolle |
|-------|--------|
| `src/model_document.rs` | `NormalizedDocument`, `DocumentFormat` |
| `src/parser_pdf.rs` | PDF einlesen, MD erzeugen, Warnings |
| `src/render_document_md.rs` | Metadaten-Block + Body (Mail-Stil) |
| `src/render_document_html.rs` | Standalone-HTML (Template wie `render_html.rs`) |
| `src/scanner.rs` | `.pdf` erkennen (`MailFileKind::Pdf` oder `InputFileKind`) |
| `src/cli.rs` | Spike: separater Codepfad `convert_pdf_file()` |
| `tests/pdf_spike.rs` | 2–3 Smoke-Tests mit Mini-Fixtures |
| `tests/fixtures/pdf/` | Synthetische PDFs (siehe §6) |

### 3.4 CLI im Spike (minimal)

Nur Batch, hinter Feature-Flag:

```toml
# Cargo.toml (Spike-Branch)
[features]
pdf-spike = ["dep:unpdf"]   # oder gewähltes Crate
```

```powershell
cargo run --features pdf-spike -- --batch `
  --input .\tests\fixtures\pdf\plain_text.pdf `
  --output .\local_out --format both
```

**Spike-Shortcut:** Scanner und CLI können im Spike **nur Einzeldatei-PDF** unterstützen (kein Verzeichnis-Mix mit `.eml`). Verzeichnis-Scan kommt in PDF-0.

---

## 4. Crate-Auswahl (Spike-Evaluation)

### 4.1 Kandidaten

| Crate | Lizenz | MD | Bilder | Tabellen | Pure Rust | Reife | Spike-Fit |
|-------|--------|----|---------|---------|-----------|-------|-----------|
| **unpdf** | MIT | ✓ | ✓ extract | ✓ | ✓ | neu (2026) | **★★★** |
| **p2m** | Apache-2.0 | ✓ | ? | ✓ | ✓ | sehr neu | ★★☆ |
| **oxidize-pdf** | prüfen | Chunks | ✓ | teils | ✓ | aktiv | ★★☆ (RAG-Fokus) |
| **pdf-inspector** | prüfen | ✓ | — | — | ✓ | Firecrawl | ★★☆ (Klassifikation) |
| **edgequake-pdf2md** | MIT/Apache | ✓ | via VLM | ✓ | pdfium+VLM | aktiv | ✗ (Cloud/Scope) |

### 4.2 Spike-Empfehlung: **unpdf** primär, **p2m** als Fallback-Test

**Tag 1 Vormittag (2 h):** Beide Crates in einem isolierten `examples/pdf_spike.rs` oder `tests/pdf_crate_eval.rs` gegen dieselben 3 Fixtures laufen lassen.

**Bewertungsmatrix pro Fixture:**

| Kriterium | Gewicht |
|-----------|---------|
| Fließtext lesbar | 30 % |
| Überschriften/Listen erhalten | 20 % |
| Tabellen brauchbar | 20 % |
| Umlaute/UTF-8 | 15 % |
| Build-Zeit / Dep-Größe | 10 % |
| API-Stabilität / Docs | 5 % |

**Go-Kriterium Crate:** ≥ 70 % Punkte auf `plain_text.pdf` + `table.pdf`, kein Clippy-/Build-Blocker auf Windows **und** Linux.

### 4.3 Warnungs-Codes (Spike)

| Code | Wann |
|------|------|
| `pdf_scanned_no_text` | Kein extrahierbarer Text (Bild-PDF) |
| `pdf_encrypted_unreadable` | Passwort nötig, Entschlüsselung fehlgeschlagen |
| `pdf_partial_extraction` | Seiten mit Text, Seiten ohne |
| `pdf_parser_error` | Parse-Fehler (mit Kurzdetail) |

Analog zu bestehendem `WarningCode` in [`src/warnings.rs`](../src/warnings.rs).

---

## 5. HTML-Strategie im Spike

**Pragmatischer Weg (kein Layout-HTML aus PDF):**

1. PDF → Markdown (Parser)
2. Markdown-Body in bestehendes HTML-Gerüst (vereinfachtes `render_html.rs`):
   - Metadaten: Title, Author, Pages, Source
   - Body: `<div class="body-content">` mit escaped Markdown als `<pre class="plain-body">` **oder** später begrenztes MD→HTML

**Spike-Minimum:** escaped Markdown in `<pre>` (wie Plain-Text-Mails).  
**PDF-0:** optional gemeinsame Markdown-Rendering-Hilfe (Überschriften `#` → `<h2>`).

---

## 6. Test-Fixtures (synthetisch, committbar)

Ordner: `tests/fixtures/pdf/`

| Datei | Erzeugung | Zweck |
|-------|-----------|--------|
| `plain_text.pdf` | `printpdf` / LibreOffice Export / online minimal | 1 Seite Fließtext DE+EN |
| `headings_lists.pdf` | Word/LibreOffice | H1–H3, Bullet-Liste |
| `table.pdf` | LibreOffice 3×3 Tabelle | Tabellenqualität |
| `scanned_empty.pdf` | Bild als PDF (1 Seite PNG) | Warning `pdf_scanned_no_text` |
| `with_image.pdf` | PDF mit eingebettetem Logo | Bild-Extraktion (optional Spike) |

**Erzeugung dokumentieren** in `tests/fixtures/pdf/README.md` (keine echten Verträge/Rechnungen committen).

**Größenlimit:** Fixtures < 500 KB gesamt.

---

## 7. Tagesplan (1,5–2 Tage)

### Tag 1 — Evaluation + Prototyp

| Block | Dauer | Aufgabe | Deliverable |
|-------|-------|---------|-------------|
| 1 | 2 h | Crate-Eval (`unpdf` vs `p2m`) mit 3 PDFs | Tabelle in §8 dieses Dokuments ausfüllen |
| 2 | 2 h | `parser_pdf.rs` + `NormalizedDocument` | `parse_pdf(path) -> NormalizedDocument` |
| 3 | 2 h | `render_document_md.rs` | `.md` mit Metadaten-Header |
| 4 | 1 h | Spike-CLI-Einstieg (`--features pdf-spike`) | 1 PDF End-to-End lokal |

### Tag 2 — HTML, Warnings, Bericht

| Block | Dauer | Aufgabe | Deliverable |
|-------|-------|---------|-------------|
| 5 | 2 h | `render_document_html.rs` + `pdf_scanned` Warning | `.html` für `plain_text.pdf` |
| 6 | 1,5 h | `tests/pdf_spike.rs` (3 Tests) | `cargo test --features pdf-spike` grün |
| 7 | 1 h | Windows + Linux Smoke (manuell) | Kurzprotokoll |
| 8 | 1,5 h | Spike-Report §8–§10 ausfüllen | Go/No-Go Empfehlung |

---

## 8. Spike-Report (nach Durchführung ausfüllen)

### 8.1 Crate-Vergleich

| Fixture | unpdf 0.7 | p2m | Gewinner |
|---------|-----------|-----|----------|
| plain_text.pdf | Lesbarer Fließtext, eine Zeile | nicht evaluiert | **unpdf** |
| headings_lists.pdf | Text extrahiert, Struktur flach | nicht evaluiert | **unpdf** |
| table.pdf | Zellen als Text (kein MD-Tabelle) | nicht evaluiert | **unpdf** (ausreichend für Spike) |
| scanned_empty.pdf | Parse ok, `pdf_scanned_no_text` | nicht evaluiert | **unpdf** |

**Entscheidung:** `unpdf` als Parser-Crate. `p2m` wurde nicht eingebunden (Spike-Zeitbox); unpdf erfüllt die Go-Kriterien auf den Fixtures.

### 8.2 Build-Metriken

| Metrik | Windows 11 | Linux |
|--------|------------|-------|
| `cargo build --release` (+feature) | ~18 s | nicht gemessen |
| Binary-Größe Delta | **+1,67 MB** (4,40 → 6,07 MB) | nicht gemessen |
| `cargo clippy --features pdf-spike` | Exit 0 | nicht gemessen |
| `cargo test` (ohne Feature) | 124 Tests grün | nicht gemessen |
| `cargo test --features pdf-spike` | 113 lib + 3 pdf_spike + 13 insta grün | nicht gemessen |

### 8.3 Qualitative Muster

- Fließtext: **LLM-tauglich** — vollständiger Satzinhalt in Markdown-Body
- Tabellen: als linearer Text (keine Gitter-Markdown-Tabelle); für PDF-0 verbesserbar
- Umlaute: ASCII-Platzhalter in Fixture; Parser unterstützt UTF-8 laut unpdf-Doku
- Gescannte PDF (Warning): **`pdf_scanned_no_text`** bei `scanned_empty.pdf`, kein Crash

---

## 9. Go / No-Go Kriterien

### Go → Phase PDF-0 (echte Implementierung)

- [x] Mindestens 1 Crate liefert auf `plain_text.pdf` **manuell bewertet „LLM-tauglich“**
- [x] Spike-Tests grün auf Windows (Linux noch offen)
- [x] Kein Cloud/OCR nötig für Baseline
- [x] Binary-Größe + Build-Zeit akzeptabel (< +10 MB, < +60 s Release-Build)
- [x] Architektur mit `NormalizedDocument` implementiert (Review vor Merge)

**Empfehlung: Go** für Phase PDF-0 nach Linux-Smoke und Team-Review.

### No-Go / Pivot

- Beide Crates scheitern an UTF-8 oder Tabellen → **oxidize-pdf** oder **pdf-inspector + unpdf** Kombination testen
- Nur VLM liefert brauchbare Ergebnisse → Scope auf „optional `--pdf-vlm`“ verschieben, nicht Default
- Binary zu groß (pdfium) → reine-Rust-Pfad priorisieren

---

## 10. Folgephasen (nach erfolgreichem Spike)

### PDF-0 — MVP (ca. 3–5 Tage)

- Scanner: `.pdf` neben `.eml`/`.msg` im Verzeichnis
- Feature-Flag entfernen oder `default` nach Stabilisierung
- insta-Snapshots für 2 PDF-Fixtures
- Manifest-Schema `source_format: "pdf"`
- Doku: `README.md`, `concept.md` §3 OCR optional klären

### PDF-1 — Mail-Anhänge (ca. 2–3 Tage)

- `--convert-pdf-attachments`
- Wiederverwendung `parser_pdf::parse_bytes`
- Markdown-Link in Mail-Body: `Anhang: [rechnung.pdf.md](...)`
- Manifest: `converted_attachments[]`

### PDF-2 — Optional (Scope-Entscheid)

- `pdf-inspector` Klassifikation Text vs. Scan
- `--ocr` mit Tesseract (opt-in)
- Seitenbereich `--pdf-pages 1-10`

---

## 11. Risiken und Mitigations

| Risiko | Mitigation |
|--------|------------|
| Junge Crates (unpdf/p2m) | Spike zeitboxen; Fallback-Crate evaluieren |
| Gescannte Mail-PDFs nutzlos ohne OCR | Klare Warning + Doku; OCR bewusst opt-in |
| Zwei parallele Pipelines (Mail/PDF) | Gemeinsames Manifest/Warning-Modul; getrennte Modelle |
| Vertrauliche Inhalte | Spike strikt lokal; kein VLM im Default |
| Fixture-Pflege | Nur synthetische PDFs; README zur Erzeugung |

---

## 12. Sofort starten (Checkliste)

```powershell
# 1. Spike-Branch
git checkout -b spike/pdf-conversion

# 2. Fixtures-Ordner anlegen
mkdir tests\fixtures\pdf

# 3. Eval-Dependency (Beispiel unpdf)
# In Cargo.toml unter [features] pdf-spike = ["dep:unpdf"]
# [dependencies.unpdf] optional = true

# 4. Erste manuelle Eval
cargo add unpdf --optional
cargo run --example pdf_eval --features pdf-spike   # oder tests/pdf_crate_eval.rs

# 5. Smoke nach Prototyp
cargo run --features pdf-spike -- --batch `
  --input .\tests\fixtures\pdf\plain_text.pdf `
  --output .\local_out --format both
```

---

## 13. Referenzen

- Konzept Nicht-Ziele (OCR): [`concept.md`](concept.md) §3
- Asset-Extraktion PDF-Anhänge (heute Rohdatei): [`src/assets.rs`](../src/assets.rs)
- Warning-System: [`src/warnings.rs`](../src/warnings.rs)
- Windows-Laufumgebung: [`Program/README.md`](../Program/README.md)
