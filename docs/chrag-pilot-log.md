# CHRAG Pilot Log — mail2llm

Dokumentation, ob und wie Kontext aus dem Workspace-Projekt **CHRAG** / **chat-history-rag** die Implementierung von **mail2llm** schärft. Technische Grundlagen P1/P2 nutzten CHRAG nicht; ab P3 beginnt die fachliche Pilotmessung.

---

## P3 – NormalizedMessage – Context Assessment

### Ziel von P3

P3 liefert das **formatneutrale interne Datenmodell** `NormalizedMessage` in `src/model.rs`. Parser (P4 `.eml`, P6 `.msg`) und Renderer (P5 Markdown, P7 HTML) hängen daran; in P3 werden **Typen und minimale Invarianten** definiert, noch **keine** Parser- oder Renderer-Logik. Akzeptanz: kompilierbares Modell gemäß `docs/concept.md` §6–7, Tests für Struktur/Serialisierung wo sinnvoll, Anbindung an den bestehenden Scanner optional vorbereitet.

### Gelesene mail2llm-Quellen

- `mail2llm/docs/concept.md` — §4 Architektur (Dual-Parser → Normalmodell), §6 Normalmodell-Felder, §7 Body-Priorität, §8–10 Markdown/HTML/Assets (Renderer-Hinweise), §12 Sicherheit
- `mail2llm/docs/backlog.md` — P3 NormalizedMessage, Abhängigkeit P4/P5/P6
- `mail2llm/src/scanner.rs` — `MailFileKind`, `ScannedMailFile`, `ScanWarning` (bereits getrennt vom Konvertierungsmodell)
- `mail2llm/src/model.rs` — Platzhalter
- `mail2llm/src/warnings.rs` — Platzhalter-Modul für spätere Konvertierungs-Warnings

### Gelesene CHRAG-Quellen

- `CHRAG/chat-history-rag-docs/docs/phase1/PHASE1_DECISION.md` — Context Package v2/v2.1, Typed Memory, Evidence, False-Context-Gates (§10–§12)
- `CHRAG/chat-history-rag-docs/docs/phase1/PHASE1_STATUS.md` — Kurzstatus Phase 1
- `CHRAG/chat-history-rag-docs/docs/phase1/Token_Optimierung_v2.1.md` — Einleitung/Gates (Token-Dichte, False Context; kein Mailbezug)
- `CHRAG/chat-history-rag-docs/docs/phase1/reports/P1-12_context_package_v2.md` — Composer v2, Trust Boundary
- `CHRAG/chat-history-rag-docs/docs/phase1/reports/P1-13_context_warnings.md` — Warning-Codes im Context Package
- `CHRAG/chat-history-rag-docs/docs/adr/ADR-0011-typed-context-memory.md` — Chunks vs. Typed Memories, Evidenzpflicht
- `CHRAG/chat-history-rag/src/context_package/warnings.rs` — Stichprobe Warning-Engine (Codes, Sammlung)
- Workspace-Suche: **keine Treffer** für `mail2llm`, `NormalizedMessage`, `mail-parser`, `msg_parser`, `.eml`/`.msg` als Produktscope

CHRAG enthält **keinen** fachlichen oder technischen Spezifikationskontext für Mail-Parsing oder `NormalizedMessage`. Vorhanden ist ausschließlich **Context-Memory / RAG / Context-Package-Composer**-Wissen.

### Relevante CHRAG-Erkenntnisse für P3

- **Keine direkte Übertragbarkeit:** Context Package, Evidence Groups, Typed Memories, Composer v2.1 und Retrieval-Gates beschreiben ein **anderes Domänenmodell** (Chat-Chunks → LLM-Kontextpaket), nicht E-Mail-Normalisierung.
- **Schwache Meta-Analogien (optional, nicht normativ):**
  - **Rohmaterial vs. strukturiertes Modell** (ADR-0011: Chunks bleiben Rohmaterial, Memories strukturiert): analog `NormalizedMessage` als gemeinsame Schicht **nach** format-spezifischen Parsern, ohne Parserlogik in Renderern.
  - **Untrusted Input:** CHRAG betont Trust Boundary und „keine Systeminstruktion“ für Kontextpakete; `concept.md` §12 definiert dasselbe Prinzip für Mail-HTML — bereits in mail2llm verankert, **nicht** durch CHRAG neu.
  - **Warnings mit stabilen Codes** (P1-13): CHRAG nutzt maschinenlesbare Warning-Codes; für mail2llm könnte `warnings.rs` später `code` + `message` führen — **P3 nur vorbereiten**, nicht CHRAG-Codes übernehmen.
  - **Herkunft/Evidenz:** `source_path` / `source_format` in `NormalizedMessage` entsprechen dem CHRAG-Gedanken „jede Aussage zurückverfolgbar“, ohne Evidence-Planner zu portieren.
- **Explizit nicht übernehmen:** `evidence_groups`, `typed_memories`, `missing_evidence_category`, Token-Budget, `False Context`-Pilotmetriken, `CTX_CONTEXT_PACKAGE_COMPOSER` — würden das Modell verfälschen (**False Context** im Sinne „falscher Projektkontext für den Agenten“).

### Relevante mail2llm-Konzeptentscheidungen für P3

- **Pflichtfelder** laut §6: `source_path`, `source_format`, Header-Kern (`message_id`, `subject`, `from`, `to`, `cc`, `date`, `headers`), `bodies`, `selected_body`, `styled_runs`, `inline_resources`, `attachments`, `warnings`.
- **Formatneutralität:** keine `.eml`/`.msg`-Spezifika in Typnamen der Body-Struktur; `source_format` enum (`Eml` / `Msg`) an Scanner anlehnbar.
- **Body-Priorität (§7):** Auflösung **`selected_body`** gehört in Parser (P4/P6); Modell hält **alle** Kandidaten (`bodies`) plus gewählten Verweis.
- **Renderer-Vorbereitung (§8–9):** `styled_runs` minimal (Offset/Länge oder Span + begrenzte Style-Attribute); volle `⟦style …⟧`-Logik erst P5.
- **Assets (§10):** Attachment-/Inline-Typen mit Pfad-Referenz und Metadaten (Dateiname, MIME, Größe, `content_id`); Extraktion P8.
- **Warnings:** Konvertierungs-Warnings **getrennt** von `ScanWarning` (Scanner); gemeinsames Modul `warnings.rs` in P3 nur als Typ(en), Sammlung an `NormalizedMessage.warnings`.
- **Serde:** für späteres Manifest (P8) `Serialize`/`Deserialize` auf Kernstrukturen erwägen — keine JSON-Persistenz in P3.

### Risiken für P3

- **Scope Creep:** CHRAG-Leser könnten Evidence/Typed-Memory-Felder in `NormalizedMessage` erwarten — strikt abwehren.
- **Zu frühe Renderer-Logik:** Style-Annotation oder HTML-Sanitization ins Modell legen (gehört P5/P7).
- **Zu schwaches Body-Modell:** nur ein `String`-Body — widerspricht §6/§7 (mehrere Parts, `selected_body`).
- **Warning-Duplikat:** `ScanWarning` und Konvertierungs-Warnings vermischen.
- **Übermodellierung:** vollständige RFC-822-Header-Map vs. pragmatische `Vec<(String, String)>` oder dedizierte Kernheader + `extra_headers`.

### Empfehlung für das NormalizedMessage-Modell

Kurz und konkret — **ausschließlich aus `concept.md` / Backlog**, CHRAG nur als negativer Scope-Check:

| Bereich | Empfehlung P3 |
|--------|----------------|
| **Kernstruktur** | `NormalizedMessage { source_path, source_format, headers: MessageHeaders, bodies, selected_body: Option<BodyKind>, styled_runs, inline_resources, attachments, warnings }` |
| **Body-Modell** | `enum BodyKind { Html, Plain, Rtf, … }` + `struct MessageBody { kind, content: String, charset: Option<String> }`; `bodies: Vec<MessageBody>`; `selected_body: Option<BodyKind>` |
| **Attachment-Modell** | `struct Attachment { filename, mime_type, size_bytes, content_id: Option<String>, … }` — Binärdaten optionaler Pfad/Handle, Extraktion P8 |
| **Warning-Modell** | `struct ConversionWarning { code: &'static str oder enum, message: String, context: Option<String> }` — getrennt von `ScanWarning`; Modul `warnings.rs` |
| **Style-/Formatierung** | `struct StyledRun { start, end, bold, italic, color: Option<String>, underline: bool }` — minimal; keine Markdown-/HTML-Erzeugung in P3 |

**Integration P2:** `ScannedMailFile.kind` → `SourceFormat` beim späteren Parser-Mapping; P3 definiert `SourceFormat` parallel zu `MailFileKind` oder als Alias/Reexport.

### Bewertung CHRAG-Nutzen

| Kriterium | Bewertung |
|---|---|
| CHRAG-Kontext vorhanden? | **ja** (Phase-0/1-Doku, Context Package, Typed Memory) |
| CHRAG-Kontext relevant? | **teilweise** (nur lose Meta-Analogien: untrusted, Warnungscodes, Roh→strukturiert) |
| Neue Erkenntnis gegenüber concept.md/backlog.md? | **nein** (keine zusätzlichen Mail-/Modellfelder) |
| False Context enthalten? | **ja** (Composer/Evidence/Typed Memory leicht mit Mail-Pipeline verwechselbar) |
| Hat CHRAG P3 geschärft? | **teilweise** (schärft **Abgrenzung** und Warning-Trennung; **nicht** die Feldliste) |
| Empfehlung: CHRAG für P3-Implementierung nutzen? | **nein** (Implementierung strikt `concept.md` §6–7; CHRAG nur in diesem Log dokumentieren) |
