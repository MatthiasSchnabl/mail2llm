# mail2llm

Rust CLI to convert `.eml`, `.msg`, and `.pdf` files to Markdown and HTML for LLM ingestion and archival review.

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
| PDF-0 | Standalone `.pdf` in scanner + CLI; `unpdf` parser; manifest `source_format: "pdf"` |

**Post-P10 (selected):** table flattening and `cid:` image refs in Markdown (`696fcaa`), `--overwrite`, terminal UI / German wizard (`57927a6`–`accb1d0`), EML plain-vs-HTML body selection (`4f5bd83`), MSG regression fixtures (`8fc8f57`), RTF/MSG warning clarity (`a616da6`).

## Installation

Requires a [Rust toolchain](https://www.rust-lang.org/tools/install) (stable). From the repository root:

```bash
cargo build --release
```

The CLI binary is written to:

```text
target/release/mail2llm      # Linux / macOS
target\release\mail2llm.exe  # Windows
```

You can run it from that path, copy it elsewhere, or add the directory to your `PATH`.

**GitHub Pre-Release (planned):** pre-built binaries for Linux and Windows may be published on GitHub Releases so you can download instead of building locally. Until then, use `cargo build --release` as above.

### Windows 11 setup

Requires a [Rust toolchain](https://www.rust-lang.org/tools/install) (stable) and **PowerShell 5.1+** (recommended over cmd.exe).

**Recommended:** one-time setup for the local `Program\` folder and global `mail2llm` command in cmd:

```powershell
.\scripts\setup-program.ps1
```

This creates:

| Path | Purpose |
|------|---------|
| `Program\mail2llm.exe` | CLI binary |
| `Program\local_samples\` | **Your input** `.eml` / `.msg` / `.pdf` files |
| `Program\local_out\` | **Converted output** |

After setup, open a **new** cmd window and run `mail2llm` from anywhere. Interactive mode defaults to `Program\local_samples` and `Program\local_out` via `MAIL2LLM_HOME`.

See [`Program/README.md`](Program/README.md) for details.

Other scripts (repository root):

```powershell
.\scripts\build-release.ps1          # build only
.\scripts\install-windows.ps1        # install to %LOCALAPPDATA%\Programs\mail2llm
.\scripts\package-windows.ps1        # ZIP under dist\
```

Smoke test with committed fixtures:

```powershell
.\target\release\mail2llm.exe --batch `
  --input .\tests\fixtures --output .\local_out `
  --format both --recursive `
  --assets --manifest --overwrite replace
```

Without full CLI flags on a TTY, the interactive German wizard starts automatically. Use `--batch` for scripts.

See [`docs/windows-smoke-report.md`](docs/windows-smoke-report.md) for the Windows verification checklist and latest smoke results.

## Output formats (LLM default)

| `--format` | Use case |
|------------|----------|
| **`md`** (recommended default) | LLM ingestion, NotebookLM-style workflows, RAG pipelines — structured, text-first artifacts |
| **`html`** | Higher layout fidelity and human archival review; mail HTML is sanitized (see [Security (HTML)](#security-html)) |
| **`both`** | Side-by-side check: compare Markdown conversion with sanitized HTML; useful for smoke tests and QA |

For production LLM workflows, prefer **`--format md`**. Add **`--assets`** when inline images or mail attachments should be extracted and referenced from Markdown (mail only; PDFs have no asset extraction in PDF-0). Add **`--manifest`** when you need a machine-readable summary of outputs, asset paths, and conversion warnings per file.

## Usage

With a TTY and without full flags, `cargo run` starts an interactive German wizard (`dialoguer`). Use **`--batch`** for scripts and CI (requires `--input`, `--output`, and `--format`).

```bash
mail2llm --help
```

### Examples by platform

Replace `./mails` and `./out` with your input and output directories. Examples use batch mode, Markdown output, recursive scan, assets, manifest, and repeatable overwrites.

**Linux / Bash**

```bash
./target/release/mail2llm --batch \
  --input ./mails --output ./out \
  --format md --recursive \
  --assets --manifest --overwrite replace
```

**Windows PowerShell**

```powershell
.\target\release\mail2llm.exe --batch `
  --input .\mails --output .\out `
  --format md --recursive `
  --assets --manifest --overwrite replace
```

**Windows cmd.exe**

```cmd
target\release\mail2llm.exe --batch ^
  --input .\mails --output .\out ^
  --format md --recursive ^
  --assets --manifest --overwrite replace
```

**Smoke / review (`both` formats)**

```bash
./target/release/mail2llm --batch \
  --input ./mails --output ./out \
  --format both --recursive \
  --assets --manifest --overwrite replace
```

**Less console output:** add `--quiet` / `-q` (errors and summary only).

### Options

| Flag | Description |
|------|-------------|
| `--input <PATH>` | Input file or directory |
| `--output <PATH>` | Output directory |
| `--format <md\|html\|both>` | Output format |
| `--recursive` | Scan directories recursively |
| `--manifest` | Write JSON manifest per file (`outputs`, `assets`, `warnings`) |
| `--assets` | Extract mail attachments and inline assets to `{stem}.assets/` |
| `--overwrite <skip\|fail\|replace>` | Behavior when outputs exist (default: `skip`) |
| `--batch` | Non-interactive mode |
| `--quiet` / `-q` | Errors and summary only |

## Output

- **Markdown:** metadata, selected body, attachments, inline resources, warnings; HTML bodies via limited HTML→MD; with `--assets`, `cid:`/`src` → relative `![alt](…)` when resolvable.
- **HTML:** standalone document; mail HTML after sanitization; plain/RTF escaped in `<pre class="plain-body">`.
- **Manifest / assets:** sidecars respect `--overwrite` together with `.md`/`.html`.

## Privacy and local files

**Do not commit real mail or local conversion output to this repository.**

| Path | Purpose | Git |
|------|---------|-----|
| `local_samples/` | Your local test corpus (real or synthetic `.eml` / `.msg`) | gitignored — never commit |
| `local_out/` | CLI output from local runs | gitignored — never commit |
| `tests/fixtures/` | Anonymized regression fixtures only | committed (no real user mail) |

- Use **`local_samples/`** and **`local_out/`** only on your machine for smoke tests and pilots (see `.gitignore`).
- **Smoke reports** (e.g. under `docs/`) must not contain mail bodies, attachments, or PII — document only technical results (counts, exit codes, warning codes, file types).
- Regression tests use synthetic `.eml` and MIT-licensed `msg_parser` `.msg` samples (`tests/fixtures/README.md`).

## Parser behavior

### EML (`src/parser_eml.rs`)

Body selection (`select_body`, since `4f5bd83`): native **Html** > **PlainText** > **GeneratedHtml**. Plain-only `.eml` files are no longer treated as HTML when `mail-parser` exposes generated HTML in the HTML slot.

### MSG (`src/parser_msg.rs`)

Body selection: **Html** → **GeneratedHtml** (from RTF when available) → **PlainText**. RTF is stored on the model but not rendered; `rtf_fallback_failed` is emitted when RTF→HTML extraction fails (plain text is still used when present). See `tests/fixtures/README.md` (`msg_parser_ascii.msg`).

## Security (HTML)

Mail HTML is untrusted. `src/sanitize.rs` uses `ammonia` plus extra filters: scripts, iframes, forms, event handlers, and external `img src` removed; `javascript:` / `data:` links filtered; inline styles allowlisted. Plain text is escaped via `ammonia::clean_text`.

## PDF (PDF-0)

- Standalone `.pdf` files are scanned alongside `.eml` / `.msg` (single file or directory, with `--recursive`).
- Text extraction via `unpdf`; scanned/image-only PDFs emit `pdf_scanned_no_text` without crashing.
- OCR is not supported (see `docs/concept.md`).
- PDF attachments inside mails are not extracted yet (planned PDF-1).

## Known limits

- No full RTF→HTML or RTF→Markdown renderer (RTF-only MSG without plain → weak/`missing_body`).
- PDF table/layout fidelity is limited; complex business PDFs may need manual review.
- HTML→MD is heuristic (complex tables, newsletter footers may leave noise).
- Inline images without `--assets` may stay as `[image]` or unresolved `cid:`.
- Regression fixtures are synthetic / `msg_parser` MIT samples only — see [Privacy and local files](#privacy-and-local-files).

## Development

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Regression: `tests/regression_snapshots.rs` (mail MD/HTML insta) and `tests/regression_document_snapshots.rs` (2× PDF × MD/HTML). Fixture notes: `tests/fixtures/README.md`, `tests/fixtures/pdf/README.md`.

See `docs/handoff-current.md`, `docs/concept.md`, `docs/backlog.md`, `docs/mvp-reality-check.md`, `docs/reports/release-readiness-check.md`.
