# mail2llm Backlog

Alle Phasen **P1–P10** sind abgeschlossen (siehe `docs/pilot-report.md`, `docs/handoff-current.md`).

| Phase | Status |
|-------|--------|
| P1 Skeleton | erledigt |
| P2 File Scanner | erledigt |
| P3 NormalizedMessage | erledigt |
| P4 .eml Parser | erledigt |
| P5 Markdown Renderer | erledigt |
| P5b HTML→Markdown (begrenzt) | erledigt |
| P6 .msg Parser | erledigt |
| P7 HTML Renderer + Sanitization | erledigt |
| P8 Assets + Manifest | erledigt |
| P9 Regression Fixtures | erledigt |
| P10 Pilot Report | erledigt |

**Nachgelagert (kein Backlog mehr, nur Doku/Qualität):** EML plain-vs-HTML (`4f5bd83`), MSG insta-Fixtures (`8fc8f57`), RTF/MSG-Warnungen (`a616da6`), Realmail-MD-Verbesserungen (`696fcaa`), Terminal-UI/`--batch`/`--quiet`/`--overwrite`.

**Offen (optional, außerhalb P1–P10):** CLI-Finalisierung (`--color-mode`, `--sanitize-html`, Verbosity aus `docs/concept.md` §11), Packaging/Release, breiterer Realmail-Smoke — siehe `docs/handoff-current.md` §12.

**Erledigt (PDF-0):** Standalone `.pdf` im Scanner und CLI (`unpdf`, Manifest `source_format: "pdf"`, insta-Snapshots). Spike-Doku: [`docs/spike-pdf-conversion.md`](spike-pdf-conversion.md).

**Geplant:** PDF-1 (PDF-Anhänge aus Mails), PDF-2 (OCR optional).
