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
| HEAD | `accb1d0` — `feat: arrow-key navigation in interactive wizard` |
| Backlog P1–P10 | abgeschlossen (siehe `docs/pilot-report.md`, Commit `a0e807b`) |
| Nachgelagerte Commits | UI/UX (`57927a6`–`accb1d0`), Refactor (`426fe7a`), HTML→MD-Fix (`eafd790`), Tabellen/Assets-MD/`--overwrite` (`696fcaa`) |

## 3. Umgesetzte Phasen

| Phase | Status | Commit | Bemerkung |
|-------|--------|--------|-----------|
| P1 Skeleton | erledigt | `5bd41ac` | CLI, Modulstruktur |
| P2 File Scanner | erledigt | `d8b4d36` | `.eml`/`.msg`, rekursiv optional |
| P3 NormalizedMessage | erledigt | `7335649` | `src/model.rs`, `warnings.rs` |
| P4 .eml Parser | erledigt | `d7a3298` | `mail-parser`, Body-Priorität Html vor Plain |
| P5 Markdown Renderer | erledigt | `5c91ae1` | `src/render_md.rs` |
| P5b HTML→MD | erledigt | `068aeaf` | `src/html_to_md.rs`, kein Roh-HTML im MD bei Fehler |
| P6 .msg Parser | erledigt | `8251196` | `msg_parser`, Html → GeneratedHtml → Plain |
| P7 HTML + Sanitization | erledigt | `20cd6ca` | `render_html.rs`, `sanitize.rs`, `ammonia` |
| P8 Assets + Manifest | erledigt | `4050d67` | `src/assets.rs`, `--assets`, `--manifest` |
| P9 Regression Fixtures | erledigt | `e2de8a4` | 4× `.eml` unter `tests/fixtures/`, insta MD+HTML |
| P10 Pilot Report | erledigt | `a0e807b` | `docs/pilot-report.md` |
| — Post-P10 Qualität | erledigt | `696fcaa`, `eafd790` | Tabellen-MD, `cid`-Bildrefs, `--overwrite` |
| — Post-P10 UX | erledigt | `57927a6`–`accb1d0` | Terminal-UI, deutscher Wizard, `--quiet`, `--batch` |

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

**README-Drift:** In `README.md` stehen bei `--manifest` / `--assets` noch Hinweise „(later)“ — im Code sind beide **implementiert**.

## 5. Parser-Stand

### EML (`src/parser_eml.rs`)

- Bibliothek: `mail-parser` 0.11
- `parse_eml` / `parse_eml_parsed` → `NormalizedMessage` + `AttachmentPayload` für P8
- **Body-Auswahl:** `Html` \| `GeneratedHtml` vor `PlainText` (`select_body`)
- Attachments/Inline-Metadaten gemappt; Parse-Fehler pro Datei → stderr, Lauf geht weiter
- Bekannt: Plain-`.eml` kann als HTML-Body gewählt werden (Heuristik `mail-parser`) → MD über HTML→MD

### MSG (`src/parser_msg.rs`)

- Bibliothek: `msg_parser` 0.3
- Gleiche Pipeline wie EML nach `NormalizedMessage`
- **Body-Auswahl:** Html → GeneratedHtml → PlainText
- RTF: als Body/Rohinhalt, kein RTF→HTML-Renderer (Warning `rtf_fallback_failed` möglich)
- Kein versioniertes `.msg`-Snapshot-Korpus (nur Unit-Tests mit konstruierten Bytes)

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

- **Unit-Tests:** 103 (lib + eingebettete Modultests)
- **Integration:** 7 (`tests/regression_snapshots.rs`, insta für 4 Fixtures × MD/HTML)
- **Fixtures:** `tests/fixtures/plain.eml`, `html_multipart.eml`, `unsafe_html.eml`, `with_attachment.eml`

## 10. Bekannte Probleme

| Problem | Schwere | Quelle |
|---------|---------|--------|
| Plain-`.eml` → HTML als `selected_body` | Qualität | `mvp-reality-check.md`, Parser-Heuristik |
| Komplexe HTML-Tabellen nur vereinfacht | Qualität | `html_to_md`, IKEA-Realtest |
| Newsletter-Footer/Tracking-Zeilen in MD | Qualität | Realmail |
| Inline-Bilder ohne `--assets` | Erwartet | `[image]` oder `cid:` ohne Auflösung |
| Kein `.msg` insta-Snapshot | Testlücke | `pilot-report.md` |
| RTF in MSG nicht gerendert | Scope | nur Warning + Roh/Plain |
| `styled_runs` selten aus Parser befüllt | Lücke | meist HTML→MD-Heuristik |
| README vs. Code (manifest/assets) | Doku | `README.md` veraltet |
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
| **Doku-Sync** | `README.md`, `handoff-p1-p6.md` widersprechen dem Code; CHRAG brauht eine Quelle der Wahrheit |
| **P9-Erweiterung: MSG-Fixtures** | Kein insta-Korpus für `.msg`; Regressionsrisiko bei `msg_parser`-Updates |
| **CLI-Finalisierung** | `--color-mode`, `--sanitize-html`, Verbosity aus `concept.md` §11 noch offen |
| **Parser-Heuristik EML** | Plain-vs-HTML-Entscheidung dokumentiert offen (Handoff §13 / MVP) |
| **RTF→Text/MD** | MSG mit RTF-only Body bleibt schwach |
| **Packaging/Release** | P1–P10 stabil, Gates grün — Kandidat für crates.io/GitHub Release, Windows/Linux CI |
| **CHRAG Re-Ingestion** | Neuer Slim-Test nur mit `handoff-current.md` + `mvp-reality-check.md` |

P8/P7/P5b sind **nicht** mehr offene Implementierungs-Backlog-Items.

## 13. CHRAG-Relevanz

| Punkt | Befund |
|-------|--------|
| `docs/handoff-p1-p6.md` | **Veraltet** — endet bei „P7 nicht geliefert“, `--format html` ohne Wirkung, Assets/Manifest Platzhalter |
| Context Package **306** (Projekt **5769**) | **False Context: nein** — kein dominanter `chrag-pilot-log`-Chunk in Slim-Ingestion |
| Scope-Grenzen im Package | **brauchbar** (§14/§15-Äquivalent), aber teils gegen veraltetes Handoff |
| `recommendation` | **conflicted** — „P5b vor P7“, obwohl P5b/P7 im Repo längst committed |
| Nächster CHRAG-Test | Ingestion-Basis: **`docs/handoff-current.md`** + **`docs/mvp-reality-check.md`**; **nicht** `handoff-p1-p6.md` allein; optional `concept.md` nur für Normativ, nicht `chrag-pilot-log.md` für Implementierungsfragen |

**Empfohlene CHRAG-Ingestion-Quellen (Slim):**

1. `docs/handoff-current.md` (dieses Dokument)
2. `docs/mvp-reality-check.md` (Realtest, gitignored Samples)

Optional ergänzend: `docs/concept.md` (Scope/Nicht-Ziele). Vermeiden für Priorisierungsfragen: `docs/chrag-pilot-log.md`, veraltetes `handoff-p1-p6.md` ohne `handoff-current.md`.
