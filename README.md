# mail2llm

Rust CLI to convert `.eml` and `.msg` mail files to Markdown and HTML for LLM ingestion and archival review.

## Status

P1–P4: CLI, scanner, `NormalizedMessage`, and `.eml` parser.

P5: Markdown renderer (`NormalizedMessage` → `.md` for `.eml` and `.msg` with `--format md` or `both`).

P5b: HTML mail bodies are converted with a **limited** built-in HTML→Markdown pass (common tags only; no CSS). See `src/html_to_md.rs` for supported tags and limits.

P6: `.msg` parser via `msg_parser` → same `NormalizedMessage` pipeline as EML. Body priority: Html → GeneratedHtml (from RTF via `msg_parser`) → PlainText. RTF is retained on the model but not rendered; when RTF is present and HTML cannot be derived, a `rtf_fallback_failed` warning is emitted (plain text is still used when available). See `tests/fixtures/README.md` (`msg_parser_ascii.msg`).

P7: HTML renderer with `ammonia` sanitization (`--format html` or `both`). Mail HTML is stripped of scripts, event handlers, external images, and disallowed inline styles.

P8: Asset extraction (`--assets`) writes `{mail}.assets/`; `--manifest` writes `{mail}.manifest.json` with outputs, assets, and warnings.

P9: Anonymized `.eml` and `msg_parser` (MIT) `.msg` fixtures under `tests/fixtures/` with `insta` snapshot tests for Markdown and HTML output.

P10: Pilot report in `docs/pilot-report.md` (backlog complete).

## Build

```bash
cargo build --release
```

## Usage

```bash
mail2llm --help
mail2llm --input ./mails --output ./out --format md
mail2llm --input ./mails --output ./out --format both --recursive --manifest --assets
```

### Options

| Flag | Description |
|------|-------------|
| `--input <PATH>` | Input file or directory |
| `--output <PATH>` | Output directory |
| `--format <md\|html\|both>` | Output format |
| `--recursive` | Scan directories recursively |
| `--manifest` | Write JSON manifest per mail (later) |
| `--assets` | Extract attachments and inline assets (later) |

## Development

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

See `docs/concept.md` and `docs/backlog.md`.
