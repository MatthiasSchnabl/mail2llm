# Test fixtures

## `.eml`

Synthetic, anonymized messages created for mail2llm regression tests (P9).

`plain.eml` is `text/plain` only; the parser must select `PlainText` even when `mail-parser` also exposes generated HTML in the HTML slot.

## `.msg`

Copied from the [`msg_parser`](https://github.com/marirs/msg-parser-rs) crate test data (MIT license, same dependency as production parser). Renamed for clarity:

| File | Upstream | Notes |
|------|----------|--------|
| `msg_parser_plain.msg` | `data/test_email.msg` | HTML body, recipients, multiple attachments |
| `msg_parser_ascii.msg` | `data/ascii.msg` | See [RTF + plain MSG](#rtf--plain-msg) below |

### RTF + plain MSG

`msg_parser_ascii.msg` (upstream `ascii.msg`) is the regression anchor for **RTF present alongside plain text**:

| Aspect | Expected behavior |
|--------|-------------------|
| Native HTML | empty |
| Plain text (`PR_BODY`) | present — rendered in Markdown/HTML output |
| RTF | present — stored as `BodyKind::Rtf` on the model, **not** selected |
| `selected_body` | `PlainText` (MSG rule: Html → GeneratedHtml → PlainText) |
| `rtf_fallback_failed` | emitted when `html_from_rtf()` fails; **not** a missing-body error |
| Warning meaning | RTF→HTML extraction failed; plain text is still used when available |
| Renderer | no RTF→HTML or RTF→Markdown conversion (by design) |

True **RTF-only** MSG files (no HTML, no plain) keep `Rtf` on the model but do not select it; expect `missing_body` plus `rtf_fallback_failed`. mail2llm does not implement an RTF renderer.

| `msg_parser_attachment.msg` | `data/attachment.msg` | Attachment metadata focus |

No real user mail. Do not commit production `.msg` files.
