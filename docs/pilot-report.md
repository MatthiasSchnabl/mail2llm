# mail2llm — Pilot Report (P1–P10)

Stand: Commit `e2de8a4` (`test: add eml fixture snapshots for md and html`).

## Ziel

Abschlussbericht nach Umsetzung des vollständigen Backlogs P1–P10: CLI, Dual-Parser, Renderer, Assets/Manifest und Regressionstests.

## Ergebnis

Das MVP-Backlog ist **vollständig umgesetzt**. Die CLI konvertiert `.eml`- und `.msg`-Dateien in Markdown und/oder sanitisiertes HTML, kann Attachments extrahieren und schreibt optionale JSON-Manifeste.

```text
--input → scanner → parse_eml | parse_msg → NormalizedMessage
  → render_md | render_html → .md / .html
  → [--assets] → {mail}.assets/
  → [--manifest] → {mail}.manifest.json
```

## Backlog-Status

| Item | Status | Commit (kurz) |
|------|--------|---------------|
| P1 Skeleton | erledigt | `5bd41ac` |
| P2 File Scanner | erledigt | `d8b4d36` |
| P3 NormalizedMessage | erledigt | `7335649` |
| P4 .eml Parser | erledigt | `d7a3298` |
| P5 Markdown Renderer | erledigt | `5c91ae1` |
| P5b HTML→MD | erledigt | `068aeaf` |
| P6 .msg Parser | erledigt | `8251196` |
| P7 HTML + Sanitization | erledigt | `20cd6ca` |
| P8 Assets + Manifest | erledigt | `4050d67` |
| P9 Regression Fixtures | erledigt | `e2de8a4` |
| P10 Pilot Report | erledigt | (dieses Dokument) |

## Qualitäts-Gates

Letzter Lauf:

```bash
cargo fmt --check   # ok
cargo test          # 87 Tests (80 unit + 7 integration snapshots)
cargo clippy --all-targets --all-features -- -D warnings   # ok
```

## Funktionsumfang

| Feature | Flag / Modul | Verhalten |
|---------|--------------|-----------|
| Markdown | `--format md\|both` | Strukturiertes MD mit Metadata, Body, Attachments, Warnings |
| HTML | `--format html\|both` | Standalone-Dokument, Body via `ammonia` sanitisiert |
| Assets | `--assets` | Schreibt `{mail}.assets/` mit Attachment-Bytes |
| Manifest | `--manifest` | Schreibt `{mail}.manifest.json` (Outputs, Assets, Warnings) |
| Rekursiv | `--recursive` | Unterordner scannen |

**Sicherheit (P7):** Scripts, Event-Handler, externe `<img src>` und unsichere URLs werden entfernt; erlaubte Inline-Styles: `color`, `font-weight`, `font-style`, `text-decoration`, `text-align`.

**Regression (P9):** Vier anonymisierte `.eml`-Fixtures unter `tests/fixtures/`; `insta`-Snapshots für MD und HTML in `tests/snapshots/`.

## Bekannte Grenzen

| Thema | Schwere | Hinweis |
|-------|---------|---------|
| Kein versioniertes `.msg`-Fixture-Korpus | Test | MSG-Snapshots fehlen; Smoke weiterhin lokal mit `msg_parser`-Daten |
| Plain-`.eml` → HTML `selected_body` | Qualität | Verhalten von `mail-parser` |
| RTF-only MSG | Erwartet | `MissingBody` bis RTF-Rendering |
| Kein `--overwrite` | UX | Bestehende Outputs werden übersprungen |
| Asset-/Manifest-Pfade | UX | Fehler wenn Sidecar bereits existiert |
| Inline-Bilder in HTML | Lücke | `cid:` bleibt erhalten, aber ohne `--assets` nicht aufgelöst |
| Kein PST/OST, GUI, MCP | Scope | Laut `concept.md` §3 |

## Empfohlener Pilot-Lauf

Lokal (gitignored):

```bash
cargo build --release
mkdir -p local_samples local_out
# Mails nach local_samples/ legen
cargo run -- --input local_samples --output local_out --format both --recursive --assets --manifest
```

Prüfen: `.md`, `.html`, `.assets/`, `.manifest.json` pro Mail; Warnings in MD/HTML/Manifest konsistent.

## Bewertung nächster Schritte (nach Backlog)

Das Backlog P1–P10 ist abgeschlossen. Sinnvolle **Follow-ups außerhalb** des aktuellen Scopes (Freigabe nötig):

1. **`--overwrite`** (`skip|fail|replace`) — heute implizit skip
2. **MSG-Snapshot-Fixtures** — anonymisierte `.msg` ins Repo
3. **Relative Asset-Referenzen** in MD/HTML bei `--assets`
4. **RTF→Markdown/HTML** für MSG ohne HTML-Body
5. **Realtest** mit Nutzer-Korpus (Update von `docs/mvp-reality-check.md`)

## Fazit

`mail2llm` erfüllt das MVP-Zielbild aus `docs/concept.md`: Mail-Dateien aus Ordnern in LLM-lesbare Markdown-Artefakte und optional sanitisiertes HTML umwandeln, mit testbarer Pipeline und dokumentierten Grenzen. Der Pilot kann mit lokalem Korpus starten; produktive Mails nicht committen.
