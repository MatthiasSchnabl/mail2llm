# Realmail Smoke Test

## Ziel

Validierung der bestehenden mail2llm-Pipeline mit lokalen, nicht committeten Beispielen (`local_samples/` → CLI → `local_out/`). Keine Code-, Test- oder Fixture-Änderungen in diesem Lauf.

## Datum / Commit

| Feld | Wert |
|------|------|
| Datum | 2026-05-31 |
| Commit | `2d230b984b88dda66f2544d0de570b1fbc4fc944` — `docs: update current handoff after doc sync` |
| CHRAG Context Package | **327** (Projekt **5774**, `hybrid_simple`, `token_estimate` 1749/2000) |
| Umgebung | Linux x86_64, Rust `cargo run` (Debug), Batch-Modus |

## Testdaten

Keine Mailinhalte dokumentiert. Keine Dateinamen mit personenbezogenen oder Shop-/Bestellbezügen im Report.

| Typ | Anzahl | Bemerkung |
|-----|-------:|-----------|
| `.eml` | 2 | `local_samples/eml/`: 1 kleine synthetische Plain-Testdatei (~0,2 KB), 1 große Realmail (~353 KB) |
| `.msg` | 3 | `local_samples/msg/`: lokale MSG-Beispiele (Größen ~10–187 KB), keine Repo-Fixtures |

Erwartete Struktur (gitignored, siehe `.gitignore`):

```text
local_samples/
  eml/    # .eml-Realmail und synthetische Tests
  msg/    # optionale .msg-Beispiele
local_out/   # CLI-Ausgabe
```

## Ausgeführte Befehle

```bash
rm -rf local_out
cargo run -- --batch \
  --input local_samples \
  --output local_out \
  --format both \
  --recursive \
  --assets \
  --manifest \
  --overwrite replace
```

Exit-Code: **0**. Keine Panics in der CLI-Ausgabe.

## Ergebnisübersicht

| Kriterium | .eml | .msg | Bemerkung |
|-----------|-----:|-----:|-----------|
| erkannt | 2 | 3 | Scanner: 5 Dateien gesamt |
| verarbeitet | 2 | 3 | Alle ohne Lauf-Abbruch |
| Markdown erzeugt | 2 | 3 | je 1× `.md` pro Mail |
| HTML erzeugt | 2 | 3 | je 1× `.html` pro Mail |
| Manifest geprüft | 2 | 3 | `--manifest`, je 1× JSON |
| Assets geprüft | 1 | 1 | `--assets`: 1 Asset-Ordner bei `.eml` (1 Anhang), 1 bei `.msg` (3 Dateien im Ordner laut CLI-Zähler) |
| Fehler | 0 | 0 | Keine `[FAILED]`-Zeilen, Exit 0 |
| Panics | nein | nein | — |

CLI-Zusammenfassung (aggregiert): 2× `.eml` geparst, 3× `.msg` geparst; 5× Markdown, 5× HTML, 5× Manifeste, 2× Asset-Ordner.

## Warnings (nur Codes, keine Inhalte)

| Typ | Warning-Code | Anzahl | Plausibilität |
|-----|--------------|-------:|---------------|
| `.eml` | — | 0 | erwartbar für diesen Lauf |
| `.msg` | `rtf_fallback_failed` | 1 | erwartbar bei Plain+RTF ohne natives HTML (vgl. Handoff §3.2, Fixtures-Doku) |

Keine `missing_body`- oder Parse-Abbruch-Warnungen in den Manifest-Auswertungen.

## Auffälligkeiten

- **Große `.eml`:** Verarbeitung ohne Panic; Asset-Extraktion (1 Anhang) und MD/HTML/Manifest wie erwartet.
- **Kleine Plain-`.eml`:** MD/HTML/Manifest ohne Assets; passt zu synthetischem Test.
- **`.msg`:** Alle drei Dateien durchlaufen; eine Datei mit `rtf_fallback_failed` (Plain weiter genutzt) — konsistent mit dokumentiertem MSG-Verhalten.
- **Qualität (nicht Gate dieses Smokes):** Bekannte Realmail-Themen aus Handoff §10 / MVP (Tabellen-Vereinfachung, Newsletter-Artefakte, `[image]` ohne Asset) wurden in diesem Lauf **nicht** inhaltlich bewertet — nur Pipeline-Stabilität und Artefakt-Erzeugung.
- **Sample-Abdeckung:** Korpus klein (2+3 Dateien); kein Ersatz für breiten Nutzer-Korpus oder insta-Regression.

## Datenschutz / Repository-Sicherheit

- `local_samples/` und `local_out/` stehen in `.gitignore` (unverändert in diesem Task).
- Weder `local_samples/` noch `local_out/` wurden committed oder gestaged.
- Keine Mailinhalte, Betreffzeilen oder personenbezogenen Daten in diesem Report.
- CLI-Log lokal (`/tmp/mail2llm-smoke-cli.log`); nicht Teil des Repos.

## Entscheidung

**Weiter zu Packaging/Release vertretbar** — mit Einschränkung:

Der Smoke-Test mit vorhandenen lokalen Samples war **vollständig durchführbar**: Batch-CLI, rekursiv, `both`, Assets, Manifest, `--overwrite replace`; alle 5 Mails verarbeitet, Gates im Projekt weiterhin grün (`cargo test` nach Report).

Empfehlung vor Release: optional weitere nicht-sensitive `.msg`/`.eml` unter `local_samples/` für breiteren Realmail-Check; Packaging nicht blockiert durch Pipeline-Fehler in diesem Lauf.
