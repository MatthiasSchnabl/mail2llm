# Windows Smoke Report — mail2llm

**Datum:** 2026-06-09  
**OS:** Windows 11 (x86_64)  
**Repository:** `C:\Users\Schnabl\Documents\Entwicklung\mail2llm`  
**Version:** `0.1.0`  
**Hinweis:** Keine Mailinhalte, keine PII — nur technische Ergebnisse.

---

## 1. Kurzfazit

**`ready` auf Windows 11**

Build, Tests, Clippy, Release-Binary und Fixture-Smoke sind grün. Packaging-Skripte unter `scripts/` erzeugen ein installierbares ZIP.

---

## 2. Ausgeführte Kommandos

| Kommando | Ergebnis |
|----------|----------|
| `cargo fmt --check` | Exit 0 |
| `cargo test` | Exit 0 — 105 Unit + 6 MSG + 13 insta-Snapshots |
| `cargo clippy --all-targets --all-features -- -D warnings` | Exit 0 |
| `cargo build --release` | Exit 0 |
| `.\target\release\mail2llm.exe --help` | Exit 0 |
| `.\target\release\mail2llm.exe --version` | `mail2llm 0.1.0` |
| `.\scripts\package-windows.ps1 -SkipBuild` | Exit 0 — ZIP unter `dist/` |
| Fixture-Smoke (siehe §3) | Exit 0 |

---

## 3. Smoke-Test (Release-Binary)

**Umgebung:** Windows 11 x86_64, Input `tests\fixtures\` (committed regression fixtures).

```powershell
.\target\release\mail2llm.exe --batch `
  --input .\tests\fixtures --output .\local_out `
  --format both --recursive --assets --manifest --overwrite replace
```

| Metrik | Ergebnis |
|--------|----------|
| Exit-Code | 0 |
| Eingabe-Dateien (Mails) | 7 (4× `.eml`, 3× `.msg`) |
| Markdown | 7 |
| HTML | 7 |
| Manifeste | 7 |
| Asset-Ordner | 3 |
| Panics / Fehler | keine |
| Erwartete Warnung | 1× `rtf_fallback_failed` bei `msg_parser_ascii.msg` |
| Scanner-Hinweis | 1× `README.md` unsupported (erwartet) |

Outputs unter `local_out\` — **nicht** für Git vorgesehen (gitignored).

---

## 4. Windows-spezifische Anpassungen

| Bereich | Änderung |
|---------|----------|
| Snapshot-Tests | Plattformstabile `$MAIL2LLM_ROOT`-Pfade in `tests/regression_snapshots.rs` |
| Markdown-Asset-Links | Forward-Slash-Pfade via `portable_path_display()` in `src/paths.rs` |
| Packaging | `scripts/build-release.ps1`, `package-windows.ps1`, `install-windows.ps1` |

Der Anwendungscode in `src/` bleibt plattformneutral; Linux-Verhalten ist unverändert.

---

## 5. Offen (Phase 2)

- GitHub Actions Matrix (Linux + Windows)
- Automatische Release-Binaries bei Git-Tags
- winget / Scoop (optional)
