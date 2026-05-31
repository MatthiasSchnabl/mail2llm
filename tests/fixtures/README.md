# Test fixtures

## `.eml`

Synthetic, anonymized messages created for mail2llm regression tests (P9).

## `.msg`

Copied from the [`msg_parser`](https://github.com/marirs/msg-parser-rs) crate test data (MIT license, same dependency as production parser). Renamed for clarity:

| File | Upstream | Notes |
|------|----------|--------|
| `msg_parser_plain.msg` | `data/test_email.msg` | HTML body, recipients, multiple attachments |
| `msg_parser_ascii.msg` | `data/ascii.msg` | RTF-heavy; may emit `rtf_fallback_failed` when HTML is empty |
| `msg_parser_attachment.msg` | `data/attachment.msg` | Attachment metadata focus |

No real user mail. Do not commit production `.msg` files.
