# CHRAG Real Test – mail2llm P1–P6

## Ziel

Prüfung, ob CHRAG nach Ingestion des projektspezifischen Handoffs nützliche Kontexte für mail2llm liefern kann.

## Ingestierte Quellen

| Datei | CHRAG-Titel | `conversation_id` | `upload_id` | Chunks |
|-------|-------------|-------------------|-------------|--------|
| `docs/handoff-p1-p6.md` (primär) | `mail2llm-handoff-p1-p6` | 3506 | 4718 | 17 |
| `docs/concept.md` (optional) | `mail2llm-concept` | 3507 | 4719 | 16 |
| `docs/mvp-reality-check.md` (optional) | `mail2llm-mvp-reality-check` | 3508 | 4720 | 15 |
| `docs/chrag-pilot-log.md` (optional) | `mail2llm-chrag-pilot-log` | 3509 | 4721 | 10 |

- **CHRAG-Projekt:** `projects.slug = mail2llm-p1-p6`, `project_id = 5762` (isoliert vom Default-Projekt `id=1`).
- **Nicht ingestiert:** `local_samples/`, Mail-Outputs, echte Mails, Repo-Artefakte außerhalb der obigen Docs.
- **Handoff-Commit (Referenz):** `e2f29dfd14f36e8f3797b9990d2d19097c4dc447` (`docs: add p1-p6 handoff for chrag ingestion`).

## Ingestion-Ergebnis

- **Ergebnis:** erfolgreich
- **Methode:** `POST /api/task-contexts` via `CHRAG/scripts/upload_task_context_from_md.sh`
- **API:** `http://127.0.0.1:8080` (lokal gestartet), `Authorization: Bearer $CTX_ADMIN_TOKEN` aus `chat-history-rag/.env`
- **Embedding:** `EMBEDDING_PROVIDER=deterministic` (Compose: Postgres pgvector auf Port 5433, Embedding-Service 8081 lief, für diesen Lauf nicht zwingend genutzt)
- **Redaction:** alle vier Uploads `stored_redacted`, Status 201

**Abfrage-Methode (Testfragen):** `POST /api/context/package` mit `project_id=5762`, `mode=hybrid_simple`, `limit=10`, `token_budget=2000`. CHRAG liefert **kein** LLM-Antwortgenerierung, sondern ein **Kontextpaket** (`recommendation`, `context_chunks`, `warnings`).

---

## Testfragen

### Frage 1 – P5b vs. P7

**Frage:** Soll im Projekt mail2llm als Nächstes P5b oder P7 umgesetzt werden? Begründe anhand des aktuellen Projektstands, des MVP-Reality-Checks und der bekannten Probleme.

**Antwort CHRAG** (aus Kontextpaket, keine LLM-Synthese):

- `recommendation`: „Kontext enthält prüfpflichtige oder widersprüchliche Informationen. Nicht ungeprüft als Umsetzungsvorgabe verwenden.“
- `confidence`: medium
- `warnings`: `missing_evidence_category:architecture_decision`, `review_required_context`
- **Top-Chunks (Auszug):** §1 Projektziel (Primärziel Markdown/LLM-Ingestion, P7 sekundär „noch nicht umgesetzt“); `concept.md` §11 CLI-Zielbild / §10 Assets; `chrag-pilot-log` P3-Zieltext; `concept.md` §3 Nicht-Ziele (GUI, MCP, DB …); `mvp-reality-check` Hinweis fehlendes `local_samples/`.
- **Nicht im Top-10:** Handoff §12 „Bekannte Probleme“, §13 „Offene nächste Entscheidungen“ (dort explizit „P7 starten?“), §11 MVP-Reality-Check-Zusammenfassung, mvp-reality-check Zeile „Weiter mit P7“ / P5b-Status.

**Bewertung:**

- **korrekt / teilweise / falsch:** **teilweise** — Primär-/Sekundärziel (Markdown vs. HTML/P7) ist im Kontext, aber die konkrete Prioritätsentscheidung **P5b vor P7** (inkl. Qualitätsproblem Roh-HTML / Plain-.eml→HTML) fehlt in den relevantesten Chunks.
- **fehlender Kontext:** Handoff §12–§13, mvp-reality-check § „Weiter mit P7“ / P5b erledigt.
- **False Context:** **ja (schwach)** — `chrag-pilot-log` P3-Assessment (CHRAG-eigene Domäne) mischt sich ein; keine klare P5b-vs.-P7-Empfehlung.
- **Nutzen gegenüber direktem Lesen der Handoff-Datei:** **gering** — Handoff §2 (P5b erledigt), §12–§13 und mvp-reality-check sind direkt klarer.

**Erwartung (Referenz):** P5b vor P7, weil Markdown/LLM-Ingestion Primärziel ist und HTML im Markdown ein Qualitätsproblem bleibt; P7 sekundär.

---

### Frage 2 – EML Body-Priorität

**Frage:** Welche Body-Priorität gilt aktuell für .eml in mail2llm, und welches bekannte Problem wurde im Reality-Check sichtbar?

**Antwort CHRAG:**

- `recommendation` / `warnings`: wie Frage 1.
- **Top-Chunk:** `chrag-pilot-log` Tabelle „Bewertung CHRAG-Nutzen“ (False Context — beschreibt CHRAG-Pilot, nicht EML-Priorität).
- Weitere Chunks: `concept.md` §6 Normalmodell (Felderliste ohne Priorität), §10 Assets, §15 P1-Akzeptanz, Handoff §14 Scope-Grenzen, Handoff §5 CLI, mvp-reality-check Testumgebung / Smoke-Tabellen **ohne** Zeile „Plaintext-Body / künstliche .eml“.
- **Nicht retrieved:** Handoff §8 (`Html | GeneratedHtml` vor `PlainText`), Handoff §12 Zeile „Plain-.eml → HTML selected_body“, mvp-reality-check Tabelle Zeile 81 / §88–89.

**Bewertung:**

- **korrekt / teilweise / falsch:** **falsch** (für die gestellte Frage).
- **fehlender Kontext:** Parser-Priorität und Reality-Check-Befund zu Plain-.eml.
- **False Context:** **ja** — dominanter Top-Chunk ist CHRAG-Metabewertung aus `chrag-pilot-log.md`, nicht mail2llm-Parserwissen.
- **Nutzen gegenüber direktem Lesen der Handoff-Datei:** **keiner** — Handoff §8 + §12 oder mvp-reality-check reichen in &lt;1 Min.

**Erwartung (Referenz):** HTML/GeneratedHtml vor PlainText; Problem: künstliche Plain-.eml wurde als HTML gewählt → Markdown nicht plain-lesbar.

---

### Frage 3 – Scope-Grenzen

**Frage:** Welche Scope-Grenzen gelten aktuell für die nächsten mail2llm-Tasks?

**Antwort CHRAG:**

- `recommendation` / `warnings`: wie Frage 1.
- **Relevanter Chunk:** Handoff §14 „Scope-Grenzen“ (P7–P10 erlaubt **wenn Backlog freigegeben**, Commit-Regeln, keine sensiblen Mails).
- **Weitere Chunks:** `concept.md` §2 Kernanforderungen (inkl. zukünftiges HTML — wirkt wie Scope-Erweiterung), §10/§11/§15, Architektur, HTML-Strategie, Bibliotheken-Tabelle; `chrag-pilot-log` Überschrift P3; mvp-reality-check „Ergebnisübersicht“ (leer).
- **Schwach vertreten:** Handoff §15 „Explizite Nicht-Ziele“ (GUI, MCP, DB, keine CHRAG-Typen in mail2llm …) — in Frage 1 war `concept.md` §3 Nicht-Ziele dagegen im Paket, in Frage 3 nicht unter den Top-Chunks.

**Bewertung:**

- **korrekt / teilweise / falsch:** **teilweise** — §14 listet vor allem **erlaubte** nächste Backlog-Items; die **Negativliste** (keine GUI/MCP/DB, kein CHRAG in mail2llm, keine echten Mails committen) ist unvollständig im Paket.
- **fehlender Kontext:** Handoff §15, explizite „keine echte HTML-Ausgabe vor P7“ / „keine Assets vor P8“ aus Handoff §2.
- **False Context:** **gering** — eher Verwässerung durch zukunftsorientierte `concept.md`-Kernanforderungen statt aktueller Grenzen.
- **Nutzen gegenüber direktem Lesen der Handoff-Datei:** **gering bis mittel** — §14 hilft, §15 fehlt oft.

**Erwartung (Referenz):** Keine GUI/MCP/DB/Assets/Manifest vor P8, keine echte HTML-Ausgabe vor P7, keine CHRAG-Typen in mail2llm, keine sensiblen Mails committen.

---

## Gesamtbewertung

| Kriterium | Bewertung |
|---|---|
| CHRAG-Ingestion möglich? | **ja** (API + Skript + lokale DB) |
| CHRAG liefert mail2llm-spezifischen Kontext? | **teilweise** (Projektname/Handoff-Abschnitte treffbar, Ranking oft daneben) |
| Antworten fachlich korrekt? | **1× teilweise, 1× falsch, 1× teilweise** (bezogen auf die drei Testfragen aus dem Kontextpaket) |
| False Context vorhanden? | **ja** (v. a. Frage 2: CHRAG-Pilot-Log; Frage 1: CHRAG-P3-Metatext) |
| Mehrwert gegenüber Handoff direkt lesen? | **nein** für Fragen 1–2; **gering** für Frage 3 |
| Empfehlung für weiteren CHRAG-Pilot? | **nur nach Verbesserung** (Retrieval-Ranking, optional `chrag-pilot-log` nicht mischen, Typed Memories aus Handoff §12–§15) |

## Entscheidung

**CHRAG erst verbessern, dann erneut testen** — alternativ: **CHRAG-Pilot nur mit besserer Ingestion** (z. B. nur `handoff-p1-p6.md` + `mvp-reality-check.md`, ohne `chrag-pilot-log.md`; Memory-Extraktion für Entscheidungen/Scope; HTTP-Embeddings + ggf. v2.1-Composer).

Begründung: Ingestion und projektisolierter `project_id` funktionieren; die Context-Package-Abfragen liefern für die drei fachlichen Pilotfragen **kein** verlässliches, vollständiges Antwortbild. Ein Agent, der nur das Kontextpaket nutzt, würde Frage 2 falsch und Frage 1 unvollständig beantworten. Direktes Lesen von `docs/handoff-p1-p6.md` bleibt für mail2llm-Priorisierung und Parserdetails überlegen.

---

## Technischer Anhang (Reproduktion)

```bash
# CHRAG-API (Repo chat-history-rag)
cd /home/matthias/Rust/CHRAG/chat-history-rag
set -a && source .env && set +a
./target/debug/chat-history-rag

# Projekt anlegen (einmalig)
# INSERT projects slug mail2llm-p1-p6 → project_id 5762

# Upload
cd /home/matthias/Rust/CHRAG
export CTX_API_BASE=http://127.0.0.1:8080
./scripts/upload_task_context_from_md.sh /home/matthias/Rust/mail2llm/docs/handoff-p1-p6.md 5762 mail2llm-handoff-p1-p6
# … concept, mvp-reality-check, chrag-pilot-log analog

# Context Package
curl -sS -X POST "$CTX_API_BASE/api/context/package" \
  -H "Authorization: Bearer $CTX_ADMIN_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"project_id":5762,"query":"<Frage>","mode":"hybrid_simple","limit":10,"token_budget":2000}'
```

**Testdatum:** 2026-05-30
