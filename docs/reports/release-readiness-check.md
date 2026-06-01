# Release-Readiness-Check — mail2llm

**Datum (initial):** 2026-06-01  
**Finalisiert:** 2026-06-01  
**Repository:** `/home/matthias/Rust/mail2llm`  
**Branch:** `master`  
**Basis-HEAD (Check):** `59720f5` — `docs: add realmail smoke report`  
**Cargo-Version:** `0.1.0`  
**Quellen (Priorität):** `docs/handoff-current.md`, `README.md`, `docs/mvp-reality-check.md`, `docs/backlog.md`, `tests/fixtures/README.md`  
**Hinweis:** Kein Release veröffentlicht, keine Version geändert, keine echten Mails committed.

---

## 1. Kurzfazit

**`ready`**

Technische Gates (fmt, test, clippy, Release-Build, Release-Smoke mit lokalem `local_samples/`) sind grün. Datenschutz im Repo ist sauber (gitignored Pfade). README-Minor-Fixes (M1–M5) sind umgesetzt — siehe [Nacharbeit README](#nacharbeit-readme). Für einen ersten **GitHub Pre-Release** (`v0.1.0`) verbleibt nur noch Packaging (Tag, Release-Artefakte); kein Code- oder Doku-Blocker.

---

## Nacharbeit README

Im Doku-Commit `docs: prepare mail2llm pre-release` wurde `README.md` ergänzt:

| Thema | Status |
|-------|--------|
| **Installation / Release-Build** | Rust-Toolchain, `cargo build --release`, Pfade `target/release/mail2llm` / `.exe`, optionaler GitHub-Pre-Release-Hinweis |
| **Plattformbeispiele** | Bash, Windows PowerShell, Windows cmd.exe (Batch, Input/Output, `--format md`, `--recursive`, `--assets`, `--manifest`, `--overwrite replace`); zusätzlich `both` für Smoke |
| **Markdown als LLM-/NotebookLM-Default** | Abschnitt „Output formats (LLM default)“ mit `--format md` / `html` / `both` |
| **Datenschutz / lokale Dateien** | Abschnitt „Privacy and local files“: keine echten Mails, `local_samples/` / `local_out/` nicht committen, Smoke-Reports ohne Mailinhalte/PII |

---

## 2. Ausgeführte Kommandos

| Kommando | Ergebnis |
|----------|----------|
| `git status --short` | leer (working tree clean) |
| `git check-ignore -v local_samples local_out` | beide via `.gitignore` ignoriert |
| `cargo fmt --check` | Exit 0 |
| `cargo test` | Exit 0 — 105 Unit + 6 MSG + 13 insta-Snapshots |
| `cargo clippy --all-targets --all-features -- -D warnings` | Exit 0 |
| `cargo build --release` | Exit 0 |
| `./target/release/mail2llm --help` | Exit 0 |
| `./target/release/mail2llm --version` | `mail2llm 0.1.0` |
| Release-Smoke (siehe § Smoke-Test) | Exit 0 |

*(Nach README-Update erneut: fmt, test, clippy, release build, `--help` — alle grün.)*

---

## 3. Befunde nach Kategorien

### Build

- Release-Build erfolgreich (`target/release/mail2llm`, ~5,8 MB).
- Keine Build-Warnungen im Release-Profil beobachtet.

### Tests

- Alle Tests grün (124 insgesamt über lib, msg_regression, regression_snapshots).
- Regression-Fixtures ausschließlich synthetisch / `msg_parser` MIT (`tests/fixtures/README.md`).

### Clippy

- `cargo clippy --all-targets --all-features -- -D warnings` ohne Befund.

### Release-Binary

- Binary lauffähig; Batch-Smoke mit Release-Binary durchgeführt (nicht nur `cargo run`).

### CLI-Hilfe

- Kurzbeschreibung und Optionen auf **Deutsch**, verständlich für den Zielkontext.
- Wichtige Flags dokumentiert: `--input`, `--output`, `--format` (md/html/both), `--recursive`, `--manifest`, `--assets`, `--overwrite`, `--batch`, `--quiet`.
- `--overwrite`-Werte in der Hilfe auf Englisch (`skip`/`fail`/`replace`) — konsistent mit clap, leicht mischbar mit deutscher UI.
- Kein dedizierter „Quick start“-Block in `--help` (akzeptabel; README trägt Onboarding).

### README / Installation

| Kriterium | Status | Anmerkung |
|-----------|--------|-----------|
| Klare Installationsanleitung | **ja** | Abschnitt „Installation“ |
| Beispiele Windows PowerShell / cmd.exe / Linux Bash | **ja** | „Examples by platform“ |
| Markdown als LLM-/NotebookLM-Default | **ja** | „Output formats (LLM default)“ |
| Assets, Manifest, HTML, Datenschutz | **ja** | Output + Security + Privacy |
| Echte Mails / lokale Outputs nicht committen | **ja** | Privacy-Abschnitt + `.gitignore` |

### Versionierung

- `Cargo.toml`: `version = "0.1.0"`.
- **Empfehlung:** `0.1.0` ist für einen ersten **Pre-Release** (`v0.1.0-pre` oder `v0.1.0`) angemessen — SemVer-konform für initiales MVP nach abgeschlossenem P1–P10-Backlog.
- Keine Versionsänderung in diesem Check vorgenommen.

### Smoke-Test (Release-Binary)

**Umgebung:** Linux x86_64, `local_samples/` vorhanden (gitignored, nicht im Repo).

```bash
rm -rf local_out
./target/release/mail2llm --batch --input local_samples --output local_out \
  --format both --recursive --assets --manifest --overwrite replace
```

| Metrik | Ergebnis |
|--------|----------|
| Exit-Code | 0 |
| Eingabe-Dateien | 5 (2× `.eml`, 3× `.msg`) |
| Markdown | 5 |
| HTML | 5 |
| Manifeste | 5 |
| Asset-Ordner | 2 |
| Panics / Fehler | keine |
| Erwartete Warnung | 1× `rtf_fallback_failed` bei `ascii.msg` (dokumentiertes Verhalten) |

Outputs unter `local_out/eml/` und `local_out/msg/` — **nicht** für Git vorgesehen.

### Datenschutz / lokale Dateien

- `.gitignore`: `/local_samples/`, `/local_out/`, `/target`.
- `git status --short`: keine gestagten sensitiven Dateien.
- Smoke nutzte lokal Realmail-Korpus (gitignored); im Report keine Mailinhalte.
- Interaktiver Default-Pfad in Code: `local_samples` / `local_out` (`src/interactive.rs`) — nur lokal relevant.

### Packaging / GitHub Release

| Option | Bewertung |
|--------|-----------|
| Lokales Release-Binary | **sofort nutzbar** — `cargo build --release`, Binary ~5,8 MB |
| GitHub Release mit Binary | **nächster Schritt** — Tag + Linux-Artefakt |
| Windows/Linux-Builds | Linux aus Check; **Windows-Binary-Check optional**, nicht release-blockierend (siehe §5) |
| CI/CD | **optional später** — nicht für v0.1.0 zwingend |
| Installer / cargo-dist / Homebrew | **überdimensioniert** für ersten Release |

---

## 4. Blocker (Release)

Keine technischen oder dokumentarischen Release-Blocker.

| ID | Schwere | Thema |
|----|---------|-------|
| — | — | Keine |

---

## 5. Offen (optional, nicht release-blockierend)

| ID | Kategorie | Status |
|----|-----------|--------|
| M6 | Release-Notes | Beim GitHub Pre-Release: Known Limits aus README + Verweis auf `docs/mvp-reality-check.md` |
| M7 | **Optional** | Windows-x86_64-Build einmal lokal oder per CI verifizieren vor Upload eines Windows-Binaries — **nicht erforderlich** für ersten Linux-only Pre-Release |
| — | Qualität | Breiterer Realmail-Korpus unter `local_samples/` (nur lokal) — optional |

### Minor Fixes (README) — erledigt

| ID | Status |
|----|--------|
| M1 Installation | erledigt |
| M2 Plattformbeispiele | erledigt |
| M3 Markdown LLM-Default | erledigt |
| M4 Datenschutz | erledigt |
| M5 Assets/Manifest gebündelt | erledigt |

---

## 6. Empfehlung

### Nächster sinnvoller Schritt

1. Git-Tag `v0.1.0` (oder `v0.1.0-pre.1`) und **GitHub Pre-Release** mit Linux-`mail2llm`-Binary + Release Notes (M6).
2. Optional: Windows-x86_64-Binary (M7) als zweites Artefakt.

### Realmail-Smoke vor Release?

- Release-Binary-Smoke mit 5 lokalen Dateien **erfolgreich** — ausreichend für Pre-Release-Basis.
- Zusätzlicher breiterer Korpus unter `local_samples/` optional, nicht blockierend.

### Erster GitHub Pre-Release?

**Ja** — Readiness-Status `ready`; Doku und Gates abgedeckt.

---

## Anhang: README-Checkliste (Detail)

| Frage | Erfüllt? |
|-------|----------|
| Klare Installationsanleitung? | Ja |
| PowerShell / cmd / Bash? | Ja |
| Markdown als LLM-Default erklärt? | Ja |
| Assets / Manifest / HTML / Datenschutz? | Ja |
| Kein Commit echter Mails / lokaler Outputs? | Ja |

---

*Erstellt durch automatisierten Release-Readiness-Check. Finalisiert nach README-Doku-Commit. Kein Commit von `local_samples/`, `local_out/` oder Mailinhalten.*
