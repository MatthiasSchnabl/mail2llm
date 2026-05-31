# mail2llm Current Handoff

Stand für CHRAG-Ingestion und Implementierungskontext. Ersetzt `docs/handoff-p1-p6.md` als **maßgebliche** Projektübersicht (das alte Handoff endet bei P6/P7-Platzhaltern und ist veraltet).

## 1. Zweck

`mail2llm` ist eine cross-platform Rust-CLI: `.eml` / `.msg` → gemeinsames `NormalizedMessage` → Markdown und/oder **sanitisiertes** HTML, optional Assets und JSON-Manifest.

Primär: LLM-lesbare Markdown-Artefakte. Sekundär: HTML mit eingeschränkter Layouttreue für Review.

Dieses Dokument beschreibt den **Ist-Stand im Repository** (Code + Git), nicht den CHRAG-Pilot-Stand von Projekt 5769 (ingestiertes Handoff/MVP teils älter).

## 2. Aktueller Commit-Stand

| Feld | Wert |
|------|------|
| Branch | `master` |
| HEAD | `346dcbf` — `docs: sync readme with current implementation` |
| Backlog P1–P10 | abgeschlossen (siehe `docs/pilot-report.md`, Commit `a0e807b`) |
| Nachgelagerte Commits | UI/UX (`57927a6`–`accb1d0`), Refactor (`426fe7a`), HTML→MD-Fix (`eafd790`), Tabellen/Assets-MD/`--overwrite` (`696fcaa`), EML Body-Auswahl (`4f5bd83`), RTF/MSG-Klarstellung (`a616da6`), Doku-Sync (`346dcbf`) |

## 3. Umgesetzte Phasen

| Phase | Status | Commit | Bemerkung |
|-------|--------|--------|-----------|
| P1 Skeleton | erledigt | `5bd41ac` | CLI, Modulstruktur |
| P2 File Scanner | erledigt | `d8b4d36` | `.eml`/`.msg`, rekursiv optional |
| P3 NormalizedMessage | erledigt | `7335649` | `src/model.rs`, `warnings.rs` |
| P4 .eml Parser | erledigt | `d7a3298` | `mail-parser`; Body-Priorität seit `4f5bd83`: natives Html > PlainText > GeneratedHtml |
| P5 Markdown Renderer | erledigt | `5c91ae1` | `src/render_md.rs` |
| P5b HTML→MD | erledigt | `068aeaf` | `src/html_to_md.rs`, kein Roh-HTML im MD bei Fehler |
| P6 .msg Parser | erledigt | `8251196` | `msg_parser`, Html → GeneratedHtml → Plain |
| P7 HTML + Sanitization | erledigt | `20cd6ca` | `render_html.rs`, `sanitize.rs`, `ammonia` |
| P8 Assets + Manifest | erledigt | `4050d67` | `src/assets.rs`, `--assets`, `--manifest` |
| P9 Regression Fixtures | erledigt | `e2de8a4` | 4× `.eml` unter `tests/fixtures/`, insta MD+HTML |
| P10 Pilot Report | erledigt | `a0e807b` | `docs/pilot-report.md` |
| — Post-P10 Qualität | erledigt | `696fcaa`, `eafd790` | Tabellen-MD, `cid`-Bildrefs, `--overwrite` |
| — Post-P10 UX | erledigt | `57927a6`–`accb1d0` | Terminal-UI, deutscher Wizard, `--quiet`, `--batch` |
| — EML Plain-vs-HTML-Heuristik | erledigt | `4f5bd83` | siehe Abschnitt 3.1 |
| — MSG-insta-Fixtures | erledigt | `8fc8f57` | 3× `.msg`, insta MD/HTML, `parser_msg` unverändert |
| — RTF/MSG-Verhalten | erledigt | `a616da6` | siehe Abschnitt 3.2 |
| — Doku-Sync / README-Abgleich | erledigt | `346dcbf` | siehe Abschnitt 3.3 |

### 3.1 EML Plain-vs-HTML-Heuristik (erledigt, `4f5bd83`)

| Aspekt | Stand |
|--------|--------|
| Commit | `4f5bd8366f7b77aa67954a80c21033e61974f9a1` |
| Code | nur `src/parser_eml.rs` (`select_body`) |
| `parser_msg` | unverändert (MSG: Html → GeneratedHtml → PlainText) |
| Reality-Check-Befund | Plain-`.eml` → HTML als `selected_body` **behoben** |
| Regel | natives `Html` > `PlainText` > `GeneratedHtml` |
| Snapshots | 3× EML-Snapshots bewusst aktualisiert (`plain`, `with_attachment`) |
| CHRAG-Report | `chat-history-rag/docs/reports/mail2llm-eml-plain-html-real-task-result.md` |

### 3.2 RTF/MSG-Verhalten (erledigt, `a616da6`)

| Aspekt | Stand |
|--------|--------|
| Commit | `a616da6` — `fix: clarify rtf msg fallback behavior` |
| Code | `src/parser_msg.rs` (Warning-Text), Tests/Doku; `parser_eml.rs` **unverändert** |
| Fixture | `tests/fixtures/msg_parser_ascii.msg` (upstream `ascii.msg`) |
| Bodies | PlainText **und** RTF vorhanden; kein natives/Generated HTML |
| `selected_body` | `PlainText`, solange PlainText vorhanden ist |
| RTF | als `BodyKind::Rtf` modelliert, **nicht** selektiert |
| `rtf_fallback_failed` | nur fehlgeschlagene RTF→HTML-Extraktion (`html_from_rtf()`); kein Missing-Body bei vorhandenem Plain |
| Renderer | kein eigener RTF→HTML- oder RTF→Markdown-Renderer |
| Snapshots | ASCII-MSG MD/HTML bewusst aktualisiert (Warning-Text) |
| CHRAG-Report | `chat-history-rag/docs/reports/mail2llm-rtf-msg-real-task-result.md` |

### 3.3 Doku-Sync / README-Abgleich (erledigt, `346dcbf`)

| Aspekt | Stand |
|--------|--------|
| Commit | `346dcbf55483659ec66db71b1af3a8aa8e0ba188` — `docs: sync readme with current implementation` |
| Code | **unverändert** |
| Tests / Snapshots / Fixtures | **unverändert** |
| `README.md` | wieder synchron zum Implementierungsstand (CLI, P5b–P10, Post-P10, Parser, Security, Grenzen); `--manifest` / `--assets` ohne „(later)“ |
| `docs/backlog.md` | P1–P10 als erledigt; nachgelagerte vs. optionale Punkte getrennt |
| `docs/mvp-reality-check.md` | Plain→HTML als **historischer, behobener** Befund (`4f5bd83`) |
| `tests/fixtures/README.md` | Markdown-Tabellenformat repariert (formal) |
| CHRAG Context Package | **326** (`recommendation_confidence: medium`, `false_context: nein`) |
| CHRAG-Report | `chat-history-rag/docs/reports/mail2llm-doc-sync-real-task-result.md` |

## 4. Tatsächlich funktionierende CLI-Optionen

| Option | Status | Bemerkung |
|--------|--------|-----------|
| `--input <PATH>` | aktiv | Datei oder Verzeichnis |
| `--output <PATH>` | aktiv | Ausgabeordner |
| `--format md\|html\|both` | aktiv | schreibt `.md`, `.html` oder beides |
| `--recursive` | aktiv | Unterordner scannen |
| `--manifest` | aktiv | `{mail}.manifest.json` pro Mail |
| `--assets` | aktiv | `{mail}.assets/` mit Attachment-Bytes |
| `--overwrite skip\|fail\|replace` | aktiv | Default `skip`; seit `696fcaa` |
| `--batch` | aktiv | erzwingt Nicht-Interaktiv; `--input`/`--output`/`--format` Pflicht |
| `--quiet` / `-q` | aktiv | nur Fehler + Zusammenfassung |
| Interaktiver Modus | aktiv | bei TTY ohne vollständige Flags: deutscher Assistent (`dialoguer`) |
| (ohne Flag) | — | `cargo run` startet Wizard, wenn stdin TTY |

**Nicht implementiert** (laut `docs/concept.md` §11, optional später): `--color-mode`, `--sanitize-html` (separater Modus), `-v`/Verbosity-Stufen.

## 5. Parser-Stand

### EML (`src/parser_eml.rs`)

- Bibliothek: `mail-parser` 0.11
- `parse_eml` / `parse_eml_parsed` → `NormalizedMessage` + `AttachmentPayload` für P8
- **Body-Auswahl (`select_body`, seit `4f5bd83`):** natives `Html` > `PlainText` > `GeneratedHtml`
- `GeneratedHtml` (Plain im HTML-Slot von `mail-parser`) verdrängt `PlainText` nicht mehr
- Multipart/alternative mit echtem HTML: weiterhin `Html` bevorzugt
- Attachments/Inline-Metadaten gemappt; Parse-Fehler pro Datei → stderr, Lauf geht weiter
- **Grenze:** inhaltlich äquivalentes natives HTML vs. Plain kann das Modell nicht sicher vergleichen (nur Part-Typ)

### MSG (`src/parser_msg.rs`)

- Bibliothek: `msg_parser` 0.3
- Gleiche Pipeline wie EML nach `NormalizedMessage`
- **Body-Auswahl:** Html → GeneratedHtml → PlainText
- RTF: als Body/Rohinhalt modelliert, nicht selektiert; kein RTF→HTML-/RTF→Markdown-Renderer
- `rtf_fallback_failed`: wenn RTF vorhanden und `html_from_rtf()` scheitert; bei gleichzeitigem PlainText klärt die Warning, dass PlainText genutzt wird (seit `a616da6`)
- Regression: 3× `.msg` unter `tests/fixtures/` mit insta MD/HTML (`msg_parser_ascii.msg` = Plain+RTF-Anker)

## 6. Renderer-Stand

### Markdown (`src/render_md.rs`, `src/html_to_md.rs`)

- Metadata, gewählter Body, Attachments, Inline Resources, Styled Runs, Warnings
- `BodyKind::Html` / `GeneratedHtml`: begrenzte HTML→MD-Konvertierung (kein CSS, Tabellen vereinfacht)
- Mit `--assets`: `cid:`/`src` → relative `![alt](…)` via `render_context::ImageRefMap`
- Bei Konvertierungsfehler: **kein** Roh-HTML im Markdown-Body (Test `html_conversion_failure_omits_raw_html`)

### HTML (`src/render_html.rs`)

- Standalone-Dokument (`<!DOCTYPE html>`, Metadata, Body, Attachments, Warnings)
- HTML-Bodies: eingebettet nach `sanitize_mail_html`
- PlainText/RTF: escaped in `<pre class="plain-body">`
- Ausgabepfad: `MailOutputPaths::html()` (spiegeln der Eingabestruktur unter `--output`)

## 7. Sanitization / Security

Modul `src/sanitize.rs`, Nutzung in P7:

| Anforderung | Umsetzung |
|-------------|-----------|
| Untrusted Mail-HTML | `ammonia` + zusätzliche Attribute-Filter |
| `script`, `iframe`, `object`, `embed`, `form` | entfernt / `clean_content_tags` |
| Event-Handler (`on*`) | Attribute verworfen |
| `javascript:` / `data:` in Links | `href` gefiltert |
| Externe Bilder | `http(s)`/`data:` `img src` entfernt; `cid:` erlaubt |
| Inline-Styles | nur Allowlist (`color`, `font-weight`, …) |
| PlainText | `ammonia::clean_text` |
| Warnung bei Stripping | `WarningCode::UnsafeHtmlRemoved` |

Kein Nachladen externer Ressourcen in der Sanitizer-Konfiguration für Mail-Body-Fragmente.

## 8. Assets / Manifest

| Aspekt | Status |
|--------|--------|
| `--assets` | **implementiert** — `write_asset_payloads`, Verzeichnis `{stem}.assets/` |
| `--manifest` | **implementiert** — `MailManifest` v1, JSON mit outputs/assets/warnings |
| Nur Flag | **nein** — beide an CLI angebunden (`src/cli.rs`) |
| Tests | **ja** — `assets.rs` Unit-Tests (Extraktion, Manifest-Idempotenz, Pfad-Sanitization) |
| Abhängigkeit Renderer | MD kann Asset-Pfade referenzieren; HTML lässt `cid:` in sanitized Body |

Sidecars respektieren `--overwrite` (gemeinsam mit `.md`/`.html`).

## 9. Tests / Gates

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Letzter dokumentierter Lauf (nach Format-Bereinigung): alle drei grün.

- **Unit-Tests:** 105 (lib + eingebettete Modultests, inkl. EML-Body-Auswahl)
- **Integration:** 13 insta-Snapshots (`tests/regression_snapshots.rs`: 4× EML + 3× MSG × MD/HTML), 6 MSG-Regression (`tests/msg_regression.rs`, inkl. ASCII Plain+RTF)
- **Fixtures:** `tests/fixtures/plain.eml`, `html_multipart.eml`, `unsafe_html.eml`, `with_attachment.eml`; MSG: `msg_parser_plain.msg`, `msg_parser_ascii.msg`, `msg_parser_attachment.msg`

## 10. Bekannte Probleme

| Problem | Schwere | Quelle |
|---------|---------|--------|
| Komplexe HTML-Tabellen nur vereinfacht | Qualität | `html_to_md`, IKEA-Realtest |
| Newsletter-Footer/Tracking-Zeilen in MD | Qualität | Realmail |
| Inline-Bilder ohne `--assets` | Erwartet | `[image]` oder `cid:` ohne Auflösung |
| `.msg` insta-Snapshots nur für 3 msg_parser-Fixtures | Testabdeckung | seit MSG-Fixtures-Task; kein breiter Nutzer-Korpus |
| RTF in MSG nicht gerendert | Scope | dokumentiert (`a616da6`); Warning + Plain wenn vorhanden; RTF-only ohne Plain → `missing_body` |
| `styled_runs` selten aus Parser befüllt | Lücke | meist HTML→MD-Heuristik |
| `cargo fmt` auf master war bis Chore ausstehend | Tooling | behoben in separatem Commit |

## 11. Explizite Nicht-Ziele

Laut `docs/concept.md` §3 und Projektscope (unverändert gültig):

- GUI, Webservice, **MCP**, **Datenbank**
- OCR, PST/OST, NotebookLM-API
- Semantische Mail-Analyse, Klassifikation
- Produktions-Installer (erster Zyklus)
- Vollständige Outlook-Historik-Kompatibilität
- CHRAG-Typen in `NormalizedMessage` portieren (Evidence, Typed Memory, Composer)
- Echte Nutzer-Mails / `local_samples` / `local_out` **nicht** committen

## 12. Nächste sinnvolle Backlog-Kandidaten

Keine feste Priorisierung — nur Kandidaten mit Begründung:

| Kandidat | Begründung |
|----------|------------|
| **Realmail-Smoke** | nicht-sensitive lokale Beispiele (`local_samples/`, `local_out/`, gitignored) gegen IKEA/Plain-Regression; nächster sinnvoller Qualitätsschritt |
| **Packaging/Release** | P1–P10 + Doku-Sync stabil — **erst nach** Realmail-Smoke und grünen Gates |
| **CHRAG Re-Ingestion** | `handoff-current.md` (dieses Update) + `mvp-reality-check.md` + `README.md` neu ingestieren vor nächstem CHRAG-Task |
| **CLI-Finalisierung** | `--color-mode`, `--sanitize-html`, Verbosity aus `concept.md` §11 noch offen |
| **RTF→Text/MD** | bewusst out of scope; RTF-only MSG ohne Plain bleibt schwach (`missing_body`) |
| ~~Doku-Sync~~ | erledigt (`346dcbf`); siehe Abschnitt 3.3 |

P8/P7/P5b sind **nicht** mehr offene Implementierungs-Backlog-Items.

## 13. CHRAG-Relevanz

| Punkt | Befund |
|-------|--------|
| `docs/handoff-p1-p6.md` | **Veraltet** — endet bei „P7 nicht geliefert“, `--format html` ohne Wirkung, Assets/Manifest Platzhalter |
| Context Package **306** (Projekt **5769**) | **False Context: nein** — kein dominanter `chrag-pilot-log`-Chunk in Slim-Ingestion |
| Scope-Grenzen im Package | **brauchbar** (§14/§15-Äquivalent), aber teils gegen veraltetes Handoff |
| `recommendation` | **conflicted** — „P5b vor P7“, obwohl P5b/P7 im Repo längst committed |
| Context Package **326** (Doku-Sync) | **partial positiv** — Scope korrekt, Recommendation brauchbar; volles Package im Prompt fehlte, Ergänzung via `handoff-current.md` nötig |
| Nächster CHRAG-Test | Ingestion-Basis: **`docs/handoff-current.md`** + **`docs/mvp-reality-check.md`** + **`README.md`**; **nicht** `handoff-p1-p6.md` allein; optional `concept.md` nur für Normativ, nicht `chrag-pilot-log.md` für Implementierungsfragen |

**Empfohlene CHRAG-Ingestion-Quellen (Slim):**

1. `docs/handoff-current.md` (dieses Dokument)
2. `docs/mvp-reality-check.md` (Realtest, gitignored Samples)

Optional ergänzend: `docs/concept.md` (Scope/Nicht-Ziele). Vermeiden für Priorisierungsfragen: `docs/chrag-pilot-log.md`, veraltetes `handoff-p1-p6.md` ohne `handoff-current.md`.
