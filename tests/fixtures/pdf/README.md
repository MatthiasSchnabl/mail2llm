# PDF test fixtures (synthetic)

Generated locally — **do not commit real contracts or invoices**.

## Regenerate

From the repository root:

```powershell
cargo run --example generate_pdf_fixtures
```

## Files

| File | Purpose |
|------|---------|
| `plain_text.pdf` | One-page text (DE/EN) for parser smoke |
| `headings_lists.pdf` | Headings and bullet-like lines |
| `table.pdf` | 3×3 text grid |
| `scanned_empty.pdf` | Gray rectangle only (no text operators) → `pdf_scanned_no_text` |

All fixtures are produced by [`examples/generate_pdf_fixtures.rs`](../../../examples/generate_pdf_fixtures.rs) using `printpdf`.
