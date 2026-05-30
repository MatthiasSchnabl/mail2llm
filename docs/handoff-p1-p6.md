# mail2llm — Handoff P1–P6 (CHRAG Ingestion)

Stand: Commit `068aeaf` (`feat: improve markdown rendering for html bodies`).  
Zweck: Kontextpaket für CHRAG — Projektstand, Entscheidungen, Grenzen. Keine Implementierungsanweisung für P7+.

---

## 1. Projektziel

**mail2llm** ist eine cross-platform Rust-CLI, die Outlook-/Mail-Dateien (`.eml`, `.msg`) in **LLM-lesbares Markdown** und optional **sanitisiertes HTML** für Archiv/Review umwandelt.

Primärer Zweck:

```text
Mail-Dateien aus lokalen Ordnern in Markdown-Artefakte für LLM-Ingestion konvertieren.
```

Sekundärer Zweck (Backlog P7, noch nicht umgesetzt):

```text
HTML-Ausgabe mit höherer Layouttreue, untrusted Mail-HTML sicher behandeln.
```

Kernanforderungen laut `docs/concept.md`: Dual-Parser → gemeinsames `NormalizedMessage` → Renderer; Attachments/Inline sichtbar; Formatierung nicht still verlieren; Windows/Linux; testbar und itemweise erweiterbar.

---

## 2. Aktueller Stand P1–P6

| Item | Status | Kurzbeschreibung |
|------|--------|------------------|
| **P1** | erledigt | Rust-Skeleton, `clap`-CLI, Modulstruktur, Gates grün |
| **P2** | erledigt | `walkdir`-Scanner für `.eml`/`.msg`, `ScanWarning` getrennt |
| **P3** | erledigt | `NormalizedMessage` in `src/model.rs`, `ConversionWarning` in `src/warnings.rs` |
| **P4** | erledigt | `.eml` via `mail-parser` → `NormalizedMessage` |
| **P5** | erledigt | Markdown-Renderer `render_md.rs`, CLI schreibt `.md` bei `--format md\|both` |
| **P5b** | erledigt (nach P6) | Begrenzte HTML→Markdown in `src/html_to_md.rs`; kein Roh-HTML im Body bei Fehler |
| **P6** | erledigt | `.msg` via `msg_parser` → `NormalizedMessage`, gleiche Pipeline wie EML |

**Pipeline heute (End-to-End für Markdown):**

```text
--input → scanner → parse_eml | parse_msg → NormalizedMessage → render_message → .md unter --output
```

**Noch nicht umgesetzt (Backlog):** P7 HTML+Sanitization, P8 Assets+Manifest, P9 Regression-Fixtures, P10 Pilot Report. Platzhalter-Module: `assets.rs`, `render_html.rs`, `sanitize.rs` (leer/kommentiert).

**CLI-Verhalten:** `--manifest` und `--assets` werden geparst, haben **keine** Laufzeitwirkung. `--format html` scannt/parst, schreibt **kein** HTML.

**Qualitäts-Gates (letzter dokumentierter Check):** `cargo fmt --check`, `cargo test` (49 Tests), `cargo clippy -D warnings` — siehe `docs/mvp-reality-check.md`.

---

## 3. Commit-Historie mit Kurzbewertung

| Hash (kurz) | Message | Bewertung |
|-------------|---------|-----------|
| `5bd41ac` | chore: add cli skeleton and project structure | **P1** — solide Basis, kein Parsing |
| `d8b4d36` | feat: add mail file scanner | **P2** — Scanner stabil, sortiert, rekursiv optional |
| `0c08396` | docs: add p3 chrag context assessment | Doku — CHRAG-Abgrenzung für P3, kein Code |
| `7335649` | feat: add normalized message model | **P3** — Modell entspricht concept §6, Tests vorhanden |
| `d7a3298` | feat: parse eml into normalized message | **P4** — EML-Priorität HTML→Plain, Warnings |
| `5c91ae1` | feat: render normalized message to markdown | **P5** — MD-Struktur, CLI-Integration |
| `8251196` | feat: parse msg into normalized message | **P6** — MSG Body-Priorität, RTF-Warning |
| `76c3930` | docs: add mvp reality check | Smoke-Test-Dokumentation, kein Korpus im Repo |
| `068aeaf` | feat: improve markdown rendering for html bodies | **P5b** — HTML→MD, LLM-tauglicher Body |

**Ein Commit pro Backlog-Item** (plus P5b und Doku) — entspricht `concept.md` §14.

---

## 4. Architekturentscheidungen

- **Dual-Parser, ein Normalmodell:** `parser_eml` / `parser_msg` → `NormalizedMessage` → `render_md` (und später `render_html`). Formatlogik **nicht** in Renderern.
- **Bibliotheken (aktuell in `Cargo.toml`):** `clap`, `anyhow`, `walkdir`, `mail-parser` 0.11, `msg_parser` 0.3. Kein `ammonia`, `serde`, `insta` bis P7/P8/P9.
- **Fehler:** Parse-Fehler pro Datei → `eprintln`, Lauf geht weiter; fehlender Input-Pfad → `bail!` vor Scan.
- **Logging:** Metadaten auf stdout (`subject`, Body-Anzahl, Warning-Anzahl); **kein** Mail-Body in Logs (MVP-Check bestätigt).
- **Sicherheit (konzeptionell, teils P7):** Mail = untrusted; keine Panics bei defekten Mails; Roh-HTML wird im MD-Renderer bei Konvertierungsfehler **nicht** ausgegeben.

```text
Input → Scanner → {EML|MSG} Parser → NormalizedMessage → Markdown Renderer → output/*.md
```

---

## 5. CLI-Entscheidungen

**Implementiert (`src/cli.rs`):**

| Flag | Verhalten |
|------|-----------|
| `--input <PATH>` | Datei oder Verzeichnis; muss existieren |
| `--output <PATH>` | Zielverzeichnis für Markdown |
| `--format md\|html\|both` | Nur `md`/`both` schreiben `.md`; `html` noch ohne Renderer |
| `--recursive` | Rekursiver Directory-Scan (`walkdir`) |
| `--manifest` | Geparst, **inaktiv** (P8) |
| `--assets` | Geparst, **inaktiv** (P8) |

**Ablauf `run()`:** `validate` → `scanner::scan` → pro Datei `parse_eml`/`parse_msg` → bei MD `write_markdown_file`.

**Markdown-Schreiben:** `render_md::md_output_path` spiegelt relative Pfade unter `--input`; **bestehende `.md` werden übersprungen** (kein `--overwrite` aus concept §11).

**Nicht implementiert (concept §11, später):** `--color-mode`, `--sanitize-html`, `-v`/Verbosity, `--overwrite`.

---

## 6. Scanner-Entscheidungen

**Modul:** `src/scanner.rs`.

- Erkennt nur Dateiendungen `.eml` und `.msg` (case-insensitive).
- **Einzeldatei:** direkte Klassifikation oder Warning „not a regular file or directory“.
- **Verzeichnis:** flach (`read_dir`) oder rekursiv (`WalkDir` mit `min_depth(1)`).
- **Sortierung:** deterministisch nach Pfad (`sort_result`).
- **Trennung:** `ScanWarning` (I/O, unbekannter Pfad) vs. `ConversionWarning` (Parser/Renderer) — keine Vermischung.

---

## 7. NormalizedMessage-Modellentscheidungen

**Modul:** `src/model.rs`.

| Feld / Typ | Entscheidung |
|------------|--------------|
| `source_path`, `source_format` | `MessageFormat` (`Eml`/`Msg`), `From<MailFileKind>` |
| `headers` | `MessageHeaders`: Kernfelder + `extra: Vec<HeaderField>` |
| `bodies` | `Vec<MessageBody>` mit `BodyKind`, `BodyOrigin`, `priority`, `is_preferred` |
| `selected_body` | `SelectedBody { kind, body_index }` — gesetzt in Parser P4/P6 |
| `attachments`, `inline_resources` | Metadaten only, **keine** Bytes (Extraktion P8) |
| `styled_runs` | `StyledRun` + `TextStyle`; Renderer kann `⟦style …⟧` nutzen |
| `warnings` | `Vec<ConversionWarning>` |

**BodyKind:** `PlainText`, `Html`, `Rtf`, `GeneratedHtml`.  
**BodyOrigin:** `NativePart`, `GeneratedFromPlain`, `GeneratedFromRtf`, `RtfToHtmlFallback`.

**Bewusst nicht im Modell:** CHRAG-Konzepte (Evidence Groups, Typed Memories, Token-Budget) — siehe `docs/chrag-pilot-log.md`.

---

## 8. EML-Parser-Entscheidungen

**Modul:** `src/parser_eml.rs`, Library: `mail-parser`.

- **API:** `parse_eml(path)`, `parse_eml_bytes` für Tests.
- **Header:** `message_id`, `subject`, `from`/`to`/`cc`/`bcc`, `date` (RFC3339 wenn parsebar), `raw_date`, übrige in `extra` (filtert MIME-Kernheader).
- **Bodies:** alle HTML-Parts, dann Text-Parts; `GeneratedHtml` wenn Plain als HTML-Slot geliefert wird.
- **Body-Auswahl (`select_body`):** `Html` \| `GeneratedHtml` vor `PlainText`; sonst `WarningCode::MissingBody` (Error).
- **Attachments:** `message.attachments()` → `Attachment` + ggf. `InlineResource` bei `is_inline` + `content_id`.
- **Warnings:** `UnsupportedCharset` bei `is_encoding_problem`; dedupliziert per Code+Message.
- **Fehler:** unlesbare Datei → `anyhow`; Parse-Fehler → Err; leere/ungültige Inputs → Err oder Warning, **kein Panic**.

**Bekannte Abweichung:** Einfache `text/plain`-`.eml` kann von `mail-parser` zusätzlich als HTML erkannt werden → `selected_body` oft HTML (MVP-Check).

---

## 9. MSG-Parser-Entscheidungen

**Modul:** `src/parser_msg.rs`, Library: `msg_parser` (`Outlook::from_slice`).

- **Header:** `subject`, `sender`/`to`/`cc`/`bcc`, `message_id` aus Headers oder Named Properties, Datum aus `message_delivery_time` / `creation_time` / `headers.date`.
- **Bodies (Reihenfolge Sammeln):** natives HTML → `html_from_rtf()` als `GeneratedHtml` → Plain `body` → dekomprimiertes RTF als `BodyKind::Rtf` (nicht für `selected_body`).
- **Body-Auswahl:** `Html` → `GeneratedHtml` → `PlainText`; nur RTF → `MissingBody`.
- **RTF:** Wenn RTF vorhanden, HTML leer, `html_from_rtf()` scheitert → `WarningCode::RtfFallbackFailed`; Plain kann trotzdem gewählt werden (`ascii.msg`-Fall).
- **Attachments:** Metadaten aus `msg_parser::Attachment`; `is_inline` wenn `content_id` gesetzt; **keine** Payload-Persistenz.
- **Tests:** Unit-Tests ohne MSG-Fixtures im Repo; Integration über `msg_parser`-Testdaten im Smoke-Test (extern, gitignored).

---

## 10. Markdown-Renderer-Entscheidungen

**Module:** `src/render_md.rs`, `src/html_to_md.rs` (P5b).

**Dokumentstruktur:**

1. `# Subject` (Placeholder `(no subject)`)
2. `## Metadata` — Source, Format, Message-ID, From, To, Cc, Date
3. `## Body` — gewählter Body über `selected_body` / `body_index`
4. `## Attachments` / `## Inline Resources` / `## Styled Runs` / `## Warnings` — nur wenn nicht leer

**Body-Rendering:**

- `PlainText` / `Rtf`: Rohtext
- `Html` / `GeneratedHtml`: `html_to_markdown` mit Hinweis `HTML_CONVERTED_NOTE`; bei Fehler `HTML_CONVERSION_FAILED`, **kein** Roh-HTML

**Formatierung (concept §8):**

- Bold/Italic via `**` / `*` aus HTML-Tags
- Unterstreichung/Farbe: `⟦style underline color=#…⟧…⟦/style⟧` (keine Semantik von Farben)
- `styled_runs` aus Modell: eigene Sektion mit gleicher Annotation

**Warnings in MD:** `- [severity/code] message` (z. B. `[warning/rtf_fallback_failed]`).

**Ausgabepfad:** `md_output_path(output_dir, input_root, source)` — spiegelt Unterordner, Extension `.md`.

---

## 11. MVP-Reality-Check-Erkenntnisse

Quelle: `docs/mvp-reality-check.md`, Commit `8251196` (+ P5b danach).

- **Kein `local_samples/` im Repo** — offizieller Lauf bricht mit „input path does not exist“ ab; Korpus gehört lokal/gitignored.
- **Ad-hoc Smoke (gitignored):** 1 `.eml`, 3 `.msg` aus `msg_parser`-Fixtures → 4× Parse + 4× `.md`, Exit 0, keine Panics.
- **Markdown:** Nach P5b HTML-Bodies lesbarer Fließtext; Warnings in MD sichtbar.
- **Attachments:** Metadaten in `## Attachments` / `## Inline Resources` (teilweise doppelte/uneinheitliche Zeilen bei `attachment.msg`).
- **CHRAG-Pilot:** Kontext für P1–P6 **nicht** als fachliche Umsetzungsquelle genutzt; neutraler Befund, kein False Context für Mail-Felder — siehe auch `docs/chrag-pilot-log.md` (P3-Assessment).

---

## 12. Bekannte Probleme

| Problem | Schwere | Hinweis |
|---------|---------|---------|
| Kein versioniertes Testkorpus | Prozess | Realtest nur lokal |
| Plain-`.eml` → HTML `selected_body` | Qualität | `mail-parser`-Verhalten |
| RTF-only MSG nicht renderbar | Erwartet | `MissingBody` bis RTF-Pfad |
| `attachment.msg` MD-Zeilen uneinheitlich | Kosmetisch | Dateiname vs. cid |
| `--format html` ohne Wirkung | Dokumentiert | P7 fehlt |
| `--manifest` / `--assets` ohne Wirkung | Dokumentiert | P8 fehlt |
| Markdown skip bei existierender `.md` | Verhalten | Kein Overwrite-Flag |
| `styled_runs` selten aus Parser befüllt | Lücke | Annotation primär aus HTML→MD |
| Keine Snapshot-/Fixture-Suite im Repo | Test | P9 offen |

---

## 13. Offene nächste Entscheidungen

1. **P7 starten?** HTML-Renderer + `ammonia`/Sanitization vs. weiter nur Markdown verfeinern.
2. **P5b nachziehen?** Reality-Check mit Nutzer-Korpus nach HTML→MD-Commit wiederholen.
3. **P6b nötig?** MVP-Check: aktuell **nicht zwingend** bei `msg_parser`-Fixtures.
4. **Overwrite-Policy:** `skip` vs. `fail` vs. `replace` (concept §11) — heute implizit skip.
5. **CHRAG-Pilot:** Weiter dokumentieren oder stoppen — bisher kein Mehrwert für Feldliste belegt.
6. **Plain-vs-HTML bei EML:** Akzeptieren, Parser anpassen, oder MD-Pfad Plain bevorzugen wenn beide vorhanden?
7. **RTF in Markdown:** RTF-Body rendern/konvertieren oder nur Warning + Plain?

---

## 14. Scope-Grenzen für nächste Tasks

**Erlaubt ohne neue Freigabe (wenn Backlog freigegeben):**

- P7: `render_html.rs`, `sanitize.rs`, `--format html|both` mit sicherem HTML
- P8: `assets.rs`, `--manifest`, `--assets`, serde JSON
- P9: anonymisierte Fixtures, `insta`-Snapshots
- P10: Pilot-/Abschlussbericht

**Regeln aus `concept.md` §14:**

- Ein Backlog-Item pro Commit
- Keine Scope-Erweiterung ohne Freigabe
- Gates vor Commit: `fmt`, `test`, `clippy`
- Keine sensiblen Mails committen

**Für CHRAG-Ingestion relevant:** Dieses Dokument + `concept.md` + `mvp-reality-check.md` + `chrag-pilot-log.md` — **kein** CHRAG-Code in mail2llm ändern als Teil von P1–P6.

---

## 15. Explizite Nicht-Ziele

Laut `docs/concept.md` §3 und Backlog-Stand:

- GUI, Webservice, MCP, Datenbank
- OCR, PST/OST
- NotebookLM-API, semantische Mail-Analyse, Klassifikation
- Produktions-Installer
- Vollständige Outlook-Historik-Kompatibilität
- **P7–P10** in diesem Handoff: **nicht geliefert** (nur Platzhalter/Flags)
- CHRAG-Konzepte in `NormalizedMessage` portieren (Evidence, Typed Memory, Composer, Token-Budget)
- Automatische Interpretation von Farben („rot = kritisch“)
- Externe Ressourcen nachladen, Scripts in Ausgabe
- Neuer Code in diesem Handoff-Schritt — **nur Dokumentation**

---

## Anhang: Modul- und Dateiübersicht

```text
src/main.rs          → cli::run
src/cli.rs           → Orchestrierung Scan → Parse → MD
src/scanner.rs       → P2
src/model.rs         → P3
src/warnings.rs      → ConversionWarning-Codes
src/parser_eml.rs    → P4
src/parser_msg.rs    → P6
src/render_md.rs     → P5
src/html_to_md.rs    → P5b
src/assets.rs        → Platzhalter P8
src/render_html.rs   → Platzhalter P7
src/sanitize.rs      → Platzhalter P7
docs/concept.md      → Normative Spezifikation
docs/backlog.md      → P1–P10 Reihenfolge
```

**Dependencies (Runtime):** `anyhow`, `clap`, `mail-parser`, `msg_parser`, `walkdir`.
