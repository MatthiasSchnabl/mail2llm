# mail2llm

Rust CLI to convert `.eml` and `.msg` mail files to Markdown and HTML for LLM ingestion and archival review.

## Status

Backlog **P1–P10** is complete. Post-P10 quality and UX fixes are on `master` (see `docs/handoff-current.md` for commit-level detail).

| Phase | Summary |
|-------|---------|
| P1–P4 | CLI, scanner, `NormalizedMessage`, `.eml` parser (`mail-parser`) |
| P5 | Markdown renderer (`--format md` or `both`) |
| P5b | Limited HTML→Markdown for mail bodies (`src/html_to_md.rs`; common tags only, no CSS) |
| P6 | `.msg` parser (`msg_parser`) → same pipeline; body priority: Html → GeneratedHtml → PlainText |
| P7 | HTML renderer + `ammonia` sanitization (`--format html` or `both`) |
| P8 | `--assets` → `{mail}.assets/`; `--manifest` → `{mail}.manifest.json` |
| P9 | Anonymized `.eml` + MIT `msg_parser` `.msg` fixtures; `insta` MD/HTML snapshots |
| P10 | Pilot report: `docs/pilot-report.md` |

**Post-P10 (selected):** table flattening and `cid:` image refs in Markdown (`696fcaa`), `--overwrite`, terminal UI / German wizard (`57927a6`–`accb1d0`), EML plain-vs-HTML body selection (`4f5bd83`), MSG regression fixtures (`8fc8f57`), RTF/MSG warning clarity (`a616da6`).

## Build

```bash
cargo build --release
```

## Usage

```bash
mail2llm --help
mail2llm --input ./mails --output ./out --format md
mail2llm --input ./mails --output ./out --format both --recursive --manifest --assets
mail2llm --batch --input ./mails --output ./out --format both --recursive --manifest --assets --overwrite replace
```

With a TTY and without full flags, `cargo run` starts an interactive German wizard (`dialoguer`). Use `--batch` for scripts/CI (requires `--input`, `--output`, `--format`).

### Options

| Flag | Description |
|------|-------------|
| `--input <PATH>` | Input file or directory |
| `--output <PATH>` | Output directory |
| `--format <md\|html\|both>` | Output format |
| `--recursive` | Scan directories recursively |
| `--manifest` | Write JSON manifest per mail (`outputs`, `assets`, `warnings`) |
| `--assets` | Extract attachments and inline assets to `{stem}.assets/` |
| `--overwrite <skip\|fail\|replace>` | Behavior when outputs exist (default: `skip`) |
| `--batch` | Non-interactive mode |
| `--quiet` / `-q` | Errors and summary only |

## Output

- **Markdown:** metadata, selected body, attachments, inline resources, warnings; HTML bodies via limited HTML→MD; with `--assets`, `cid:`/`src` → relative `![alt](…)` when resolvable.
- **HTML:** standalone document; mail HTML after sanitization; plain/RTF escaped in `<pre class="plain-body">`.
- **Manifest / assets:** sidecars respect `--overwrite` together with `.md`/`.html`.

## Parser behavior

### EML (`src/parser_eml.rs`)

Body selection (`select_body`, since `4f5bd83`): native **Html** > **PlainText** > **GeneratedHtml**. Plain-only `.eml` files are no longer treated as HTML when `mail-parser` exposes generated HTML in the HTML slot.

### MSG (`src/parser_msg.rs`)

Body selection: **Html** → **GeneratedHtml** (from RTF when available) → **PlainText**. RTF is stored on the model but not rendered; `rtf_fallback_failed` is emitted when RTF→HTML extraction fails (plain text is still used when present). See `tests/fixtures/README.md` (`msg_parser_ascii.msg`).

## Security (HTML)

Mail HTML is untrusted. `src/sanitize.rs` uses `ammonia` plus extra filters: scripts, iframes, forms, event handlers, and external `img src` removed; `javascript:` / `data:` links filtered; inline styles allowlisted. Plain text is escaped via `ammonia::clean_text`.

## Known limits

- No full RTF→HTML or RTF→Markdown renderer (RTF-only MSG without plain → weak/`missing_body`).
- HTML→MD is heuristic (complex tables, newsletter footers may leave noise).
- Inline images without `--assets` may stay as `[image]` or unresolved `cid:`.
- Regression fixtures are synthetic / `msg_parser` MIT samples only — **do not commit real user mail**.

## Development

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Regression: `tests/regression_snapshots.rs` (4× `.eml` + 3× `.msg` × MD/HTML insta snapshots). Fixture notes: `tests/fixtures/README.md`.

See `docs/handoff-current.md`, `docs/concept.md`, `docs/backlog.md`, `docs/mvp-reality-check.md`.
