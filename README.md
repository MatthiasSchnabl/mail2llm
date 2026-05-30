# mail2llm

Rust CLI to convert `.eml` and `.msg` mail files to Markdown and HTML for LLM ingestion and archival review.

## Status

P1–P3: CLI, mail file scanner, and `NormalizedMessage` model — no conversion yet.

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
