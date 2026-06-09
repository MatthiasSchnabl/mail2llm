# mail2llm – Konzept und Implementierungsrahmen

## 1. Ziel

`mail2llm` ist ein cross-platform Rust-CLI zur Konvertierung von Outlook-/Mail-Dateien (`.eml`, `.msg`) und standalone PDFs (`.pdf`) nach Markdown und HTML.

Primärer Zweck:

```text
Mail-Dateien aus lokalen Ordnern in LLM-lesbare Text-/Markdown-Artefakte umwandeln.
```

Sekundärer Zweck:

```text
HTML-Ausgabe mit höherer Layouttreue für Archiv- oder Review-Zwecke erzeugen.
```

## 2. Kernanforderungen

Das Tool soll:

* `.eml`-Dateien lesen
* `.msg`-Dateien lesen
* standalone `.pdf`-Dateien lesen (Text-Extraktion, kein OCR)
* Mail-Formate in ein gemeinsames internes Normalmodell (`NormalizedMessage`) überführen
* PDFs in ein separates Dokumentmodell (`NormalizedDocument`) überführen
* Markdown ausgeben
* HTML ausgeben
* Attachments und Inline-Ressourcen sichtbar behandeln
* wichtige Formatierung nicht still verlieren
* untrusted Mail-HTML sicher behandeln
* auf Windows und Linux lauffähig sein
* testbar und schrittweise erweiterbar sein

## 3. Nicht-Ziele

Nicht Bestandteil des MVP:

* GUI
* Webservice
* MCP
* Datenbank
* OCR (optional später; gescannte PDFs erhalten eine Warning)
* PST-/OST-Verarbeitung
* NotebookLM-API-Integration
* semantische Mail-Analyse
* automatische Klassifikation von Mail-Inhalten
* produktionsreife Installer im ersten Zyklus
* vollständige Outlook-Kompatibilität für alle historischen Sonderfälle

## 4. Architekturentscheidung

Die Architektur ist ein Dual-Parser mit gemeinsamem Normalmodell:

```text
Input-Ordner
→ Dateiscanner
→ .eml Parser
→ .msg Parser
→ NormalizedMessage
→ Markdown Renderer
→ HTML Renderer
→ Assets / Manifest
```

Formatbezogene Parserlogik darf nicht in die Renderer gelangen.

Renderer arbeiten ausschließlich auf dem gemeinsamen `NormalizedMessage`.

## 5. Geplante Bibliotheken

Vorläufige technische Entscheidungen:

| Zweck                 | Bibliothek                                       |
| --------------------- | ------------------------------------------------ |
| CLI                   | `clap`                                           |
| Fehlerbehandlung      | `anyhow`, später ggf. `thiserror`                |
| Dateiscanner          | `walkdir`                                        |
| `.eml` Parsing        | `mail-parser`                                    |
| `.msg` Parsing        | `msg_parser`                                     |
| HTML Sanitization     | `ammonia`                                        |
| HTML/CSS Verarbeitung | später `css_inline`, `scraper`, `csscolorparser` |
| Snapshot Tests        | `insta`                                          |
| JSON Manifest         | `serde`, `serde_json`                            |

Versionen werden in `Cargo.lock` stabilisiert.

## 6. Normalmodell

Das interne Modell soll mindestens abbilden:

```text
NormalizedMessage
- source_path
- source_format
- message_id
- subject
- from
- to
- cc
- date
- headers
- bodies
- selected_body
- styled_runs
- inline_resources
- attachments
- warnings
```

Das Modell ist bewusst formatneutral.

## 7. Body-Priorität

Für `.eml`:

```text
HTML-Part
→ generierte HTML-Alternative, falls sinnvoll
→ Plaintext
```

Für `.msg`:

```text
HTML
→ HTML aus RTF
→ RTF-zu-HTML-Fallback
→ Plaintext
```

Wenn kein sinnvoller Body gefunden wird, muss eine Warning erzeugt werden.

## 8. Markdown-Strategie

Markdown ist der Default für LLM-Ingestion.

Markdown muss:

* Header-Metadaten sichtbar machen
* Body lesbar ausgeben
* Attachments sichtbar referenzieren
* Warnings sichtbar anzeigen
* wichtige Formatierung nicht still verlieren

Fett und kursiv können nativ als Markdown dargestellt werden.

Farbe und Unterstreichung werden nicht geraten, sondern sichtbar annotiert, zum Beispiel:

```text
⟦style color=#ff0000 underline⟧Text⟦/style⟧
```

Farbbedeutungen wie „rot = kritisch“ dürfen nicht automatisch interpretiert werden.

## 9. HTML-Strategie

HTML ist ein zusätzlicher Fidelity-/Archivmodus.

HTML-Ausgabe muss sanitisiert werden.

Externe Ressourcen dürfen nicht nachgeladen werden.

Zulässige Inline-Styles werden eng begrenzt, zum Beispiel:

```text
color
font-weight
font-style
text-decoration
```

Unsichere Inhalte werden entfernt oder neutralisiert.

## 10. Asset-Strategie

Für jede Mail kann optional ein Asset-Verzeichnis erzeugt werden:

```text
mail-000001.md
mail-000001.html
mail-000001.assets/
mail-000001.manifest.json
```

Attachments und Inline-Bilder werden nicht blind in den Haupttext eingebettet.

Default:

```text
Markdown: Assets extrahieren und relativ referenzieren
HTML: kleine data-URI nur optional, sonst extrahieren
```

## 11. CLI-Zielbild

Geplante CLI-Optionen:

```text
mail2llm
  --input <PATH>
  --output <PATH>
  --format <md|html|both>
  [--recursive]
  [--manifest]
  [--assets]
  [--overwrite <skip|fail|replace>]
  [--color-mode <ignore|annotate|metadata|both>]
  [--sanitize-html <safe|strict>]
  [-v|-vv|-vvv]
```

Für den ersten Schritt reicht:

```text
--input
--output
--format
--recursive
--manifest
--assets
```

## 12. Sicherheitsregeln

Mail-Inhalte sind untrusted Input.

Regeln:

* keine externen Ressourcen nachladen
* keine Scripts übernehmen
* kein unsanitized HTML ausgeben
* keine Panics bei defekten Mails
* Pfade sicher behandeln
* Attachments nicht ausführen
* data-URI-Größe begrenzen
* Warnings bei unsicheren oder nicht unterstützten Fällen erzeugen

## 13. Teststrategie

Mindest-Gates pro Commit:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Zusätzliche Tests ab Renderer-Phase:

```text
Snapshot-Tests für Markdown
Snapshot-Tests für HTML
Security-Fixtures für HTML-Sanitization
Fixture-Tests für .eml und .msg
```

Keine echten sensiblen Mails committen.

Testmails müssen anonymisiert oder künstlich erzeugt sein.

## 14. Implementierungsregeln für Cursor

Cursor soll itemweise arbeiten.

Regeln:

```text
- ein Backlog-Item pro Commit
- keine Scope-Erweiterung ohne Freigabe
- keine UI bauen
- kein MCP bauen
- keine Datenbank bauen
- keine NotebookLM-API bauen
- Tests vor jedem Commit ausführen
- nach jedem Item kurzen Bericht schreiben
```

## 15. Erste Implementierungsphase

Start mit P1:

```text
Projekt-Skeleton und CLI-Vertrag
```

Akzeptanzkriterien P1:

```text
- Rust-Projekt kompiliert
- CLI --help funktioniert
- Optionen --input, --output, --format, --recursive, --manifest, --assets existieren
- Modulstruktur ist angelegt
- cargo fmt/test/clippy grün
- noch keine echte Mail-Konvertierung
```
