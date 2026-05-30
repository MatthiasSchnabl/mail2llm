# MVP Reality Check

## Ziel

Prüfung des aktuellen Stands nach P6 (CLI, Scanner, NormalizedMessage, `.eml`/`.msg`-Parser, Markdown-Renderer).

## Getesteter Commit

`82511968135def83cfecc03d834701b76c8d1ffa` — feat: parse msg into normalized message

## Testumgebung

- OS: Linux 6.17.0-35-generic (Ubuntu 24.04, x86_64)
- Rust-Version: `rustc 1.95.0 (59807616e 2026-04-14)`
- Befehl (Soll-Test): `cargo run -- --input local_samples --output local_out --format md --recursive`

## Testdaten

### Projekteigenes Korpus

Zum Prüfzeitpunkt existierte **`local_samples/` nicht** im Repository-Arbeitsbaum. Der Soll-Befehl endete daher mit:

```text
Error: input path does not exist: local_samples
```

**Erwartete Struktur** (nicht committen, in `.gitignore`):

```text
local_samples/
  *.eml                 # eine oder mehrere RFC-822-Dateien
  **/*.eml              # optional verschachtelt
  *.msg / **/*.msg      # Outlook-MSG-Dateien
local_out/              # CLI-Ausgabe (Markdown), ebenfalls gitignored
```

Empfehlung: anonymisierte oder künstliche Mails lokal ablegen; keine sensiblen Produktiv-Mails versionieren.

### Ergänzender Smoke-Test (ad-hoc, nicht im Repo)

Für einen **integrativen Realitäts-Check ohne Commit** wurde einmalig `local_samples/` angelegt (gitignored):

| Typ | Anzahl | Bemerkung |
|---|---:|---|
| .eml | 1 | Künstliche Plaintext-Testmail (`plain-test.eml`) |
| .msg | 3 | Kopien aus `msg_parser` 0.3.6 Testdaten (`ascii.msg`, `attachment.msg`, `test_email_4.msg`) |

Dieser Smoke-Test ist **kein Ersatz** für ein projekteigenes, vom Nutzer kuratiertes Korpus — er zeigt nur, dass die Pipeline mit bekannten Fixtures durchläuft.

## Ergebnisübersicht

### Offizieller Lauf (ohne `local_samples/`)

| Kriterium | .eml | .msg | Bemerkung |
|---|---|---|---|
| erkannt | — | — | Kein Input-Pfad |
| geparst | — | — | CLI bricht vor Scan ab |
| Markdown geschrieben | — | — | — |
| Subject korrekt | — | — | — |
| Body vorhanden | — | — | — |
| Attachments sichtbar | — | — | — |
| keine Panics | ja | ja | Sauberer Fehler `input path does not exist` |

### Ad-hoc Smoke (`local_samples/` wie oben)

| Kriterium | .eml | .msg | Bemerkung |
|---|---|---|---|
| erkannt | 1/1 | 3/3 | Scanner + rekursiv OK |
| geparst | 1/1 | 3/3 | Kein Parse-Abbruch |
| Markdown geschrieben | 1/1 | 3/3 | 4 `.md` unter `local_out/` |
| Subject korrekt | ja | ja | Subject in Metadata-Sektion stimmt mit Parser-Log überein |
| Body vorhanden | ja | ja | Siehe Markdown-Qualität unten |
| Attachments sichtbar | n/a | teilweise | Metadaten bei `attachment.msg` in `## Attachments` / `## Inline Resources`; andere Fixtures ohne Anhänge |
| keine Panics | ja | ja | Exit-Code 0 |

### Markdown-Qualität (bekannte P5-Grenze)

| Aspekt | .eml | .msg | Bemerkung |
|---|---|---|---|
| LLM-tauglicher Fließtext | eingeschränkt | eingeschränkt | HTML-Body wird mit Hinweis `_Body is HTML; full HTML-to-Markdown conversion is not implemented yet._` plus Roh-HTML ausgegeben |
| Plaintext-Body | eingeschränkt | ja (`ascii.msg`) | Künstliche `.eml` wurde von `mail-parser` zusätzlich als HTML-Part erkannt → HTML-Auswahl |
| Warnings in MD | — | ja | z. B. `rtf_fallback_failed` bei `ascii.msg` |

## Fehler / Auffälligkeiten

- **Kein Nutzer-Korpus:** Realtest mit eigenen `.eml`/`.msg` im Projektordner war zum Dokumentationszeitpunkt nicht möglich.
- **CLI-Logs:** Es werden **Metadaten** geloggt (`subject=Some(...)`, Pfad, Body-Anzahl, Warning-Codes) — **kein Mail-Body** in stdout/stderr des Smoke-Laufs.
- **Markdown-Ausgabe:** Enthält bei HTML-Mails den **vollen HTML-Rohinhalt** in der Datei (erwartet bis P5b/P7); nicht für Logs gedacht, aber bei Review sensibel behandeln.
- **`.eml` Plain → HTML:** Selbst einfache `text/plain`-`.eml` kann als HTML-`selected_body` landen; Markdown ist dann nicht „plain lesbar“.
- **`.msg` RTF:** `ascii.msg` erzeugt plausibel `rtf_fallback_failed`, liefert aber Plaintext-Body — akzeptabel.
- **`attachment.msg`:** Attachment- und Inline-Metadaten werden ausgegeben; teils doppelte/uneinheitliche Zeilen (Dateiname vs. `cid:`-Einträge) — kosmetisch, kein Laufzeitfehler.
- **`--format html`:** Noch ohne Renderer (P7) — bewusst außerhalb dieses Checks.

## CHRAG-Pilot-Befund

Bisheriger Befund:
CHRAG context not available or not relevant for mail2llm implementation tasks P1–P6.

Bewertung:

- CHRAG wurde nicht als fachliche Umsetzungsquelle genutzt.
- mail2llm wurde primär aus `concept.md`, `backlog.md` und Library-Dokumentation umgesetzt.
- Für den CHRAG-Pilot bedeutet das: externer Projektnutzen bisher nicht belegt.

## Entscheidung

**Weiter mit P7**, sofern HTML-Ausgabe und Sanitization als nächster Backlog-Schritt gewünscht sind.

Begründung:

- `.eml` und `.msg` werden in der Pipeline **erkannt, geparst und nach Markdown geschrieben** (Smoke-Test).
- Keine Panics; Parse-Fehler werden wie spezifiziert als Fehler gemeldet.
- **P6b** (`.msg`-Parser stabilisieren) derzeit **nicht zwingend** — Parser arbeitet mit `msg_parser`-Fixtures.
- **P5b** (Markdown-Qualität / HTML→Markdown oder bessere Plaintext-Auswahl) ist **parallel sinnvoll**, blockiert P7 aber nicht: HTML-Renderer ist separater Pfad.
- **CHRAG-Pilot stoppen** wäre aus diesem Check allein nicht begründet (neutraler Befund, kein False Context); Abbruch nur bei expliziter Pilot-Entscheidung.

## Gates (nach Check)

```bash
cargo fmt --check   # OK
cargo test          # 49 passed
cargo clippy --all-targets --all-features -- -D warnings   # OK
```
