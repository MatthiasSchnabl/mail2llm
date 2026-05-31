# MVP Reality Check

## Ziel

Prüfung des aktuellen Stands nach P10 (CLI, Parser, Markdown/HTML, Assets, Manifest, Realmail-Verbesserungen).

## Testumgebung

- OS: Linux (Ubuntu, x86_64)
- Rust: `cargo test` / `cargo clippy` im Projektroot
- **Interaktiv (TTY):** `cargo run` — Assistent mit Pfeiltasten (↑↓), Leertaste (Mehrfachauswahl), Enter; Dateien standardmäßig alle vorausgewählt
- **Batch:**

```bash
cargo run -- --batch --input local_samples --output local_out --format both --recursive --assets --manifest --overwrite replace
```

- **Weniger Ausgabe:** `--quiet` / `-q` (nur Fehler und Zusammenfassung)

## Testdaten (`local_samples/`, gitignored)

```text
local_samples/
  eml/
    plain-test.eml
    IKEA - Bestellbestätigung.eml   # Realmail, PII — nicht committen
  msg/                              # optional, z. B. msg_parser-Fixtures
local_out/                          # CLI-Ausgabe, gitignored
```

## Ergebnisübersicht (Stand nach Realmail-Pass)

| Kriterium | Status | Bemerkung |
|---|---|---|
| `.eml` erkannt & geparst | ja | inkl. große Newsletter-/Shop-Mails |
| Markdown geschrieben | ja | HTML→MD mit Tabellen-Flattening |
| HTML geschrieben | ja | P7, Ammonia-Sanitization |
| Assets extrahiert | ja | mit `--assets` |
| Manifest | ja | mit `--manifest` |
| `--overwrite` | ja | `skip` (Default), `fail`, `replace` |
| Keine Panics (UTF-8) | ja | Fix in `html_to_md` (char-basiert) |
| Bilder in MD referenziert | teilweise | `![alt](rel/path)` wenn `--assets` und `cid:`/`src` aufgelöst |

## IKEA-Realmail (`IKEA - Bestellbestätigung.eml`, ~361 KB)

**Befehl (lokal):**

```bash
cargo run -- --input "local_samples/eml/IKEA - Bestellbestätigung.eml" \
  --output local_out --format both --assets --manifest --overwrite replace
```

**Ergebnis:**

- Lauf ohne Panic; 1 PDF-Anhang unter `*.assets/`
- Markdown: Bestelldaten, Adressen und Tabelleninhalte **LLM-tauglich lesbar**
- Vor Verbesserungen: doppelte Tabellenzeilen, `[image]`-Platzhalter, Newsletter-HTML-Artefakte

**Nach Umsetzung (Hoch/Mittel):**

| Thema | Verbesserung |
|---|---|
| Tabellen | 2-Spalten → `**Label**: Wert`; identische Zellen/Zeilen dedupliziert |
| Bilder | `cid:` → `![alt](mail.assets/…)` wenn Asset extrahiert |
| Outputs | `--overwrite replace` für wiederholbare Realtests |
| Ablage | Realmail nur unter `local_samples/`, nicht im Repo |

**Verbleibende Grenzen:**

- Kein vollständiger HTML-Tabellen-Renderer (komplexe `colspan`/Layout-Tabellen bleiben vereinfacht)
- Newsletter-Footer/Tracking-Blöcke können noch Störzeilen erzeugen
- Inline-Bilder ohne extrahiertes Asset oder ohne passende `cid`-Map bleiben `[image]`

## Smoke (kleine Fixtures)

| Typ | Ergebnis |
|---|---|
| `plain-test.eml` | MD mit Metadata + Body |
| `tests/fixtures/*.eml` | insta-Snapshots (Regression) |
| `.msg` (msg_parser) | parse + MD/HTML wie zuvor dokumentiert |

## Fehler / Auffälligkeiten

- **Kein Nutzer-Korpus im Repo** — beabsichtigt (`.gitignore`); Realtests lokal mit `local_samples/`
- **Plain-`.eml` wurde als HTML ausgewählt** *(historischer Befund, Smoke vor Fix)* — Parser wählte bei plain-only `.eml` fälschlich `GeneratedHtml` statt `PlainText`; Markdown lief dann über HTML→MD. **Behoben** durch `4f5bd8366f7b77aa67954a80c21033e61974f9a1` — `fix: improve eml plain html body selection` (`src/parser_eml.rs`: natives Html > PlainText > GeneratedHtml).
- **CHRAG-Pilot:** weiterhin kein fachlicher Implementierungshebel für mail2llm (siehe `docs/chrag-real-test-p1-p6.md`)

## Gates

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```
