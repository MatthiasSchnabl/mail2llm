//! mail2llm – convert `.eml`, `.msg`, and `.pdf` files to Markdown and HTML.

pub mod assets;
pub mod cli;
pub mod error;
pub mod html_to_md;
pub mod interactive;
pub mod io_util;
pub mod limits;
pub mod model;
pub mod model_document;
pub mod overwrite;
pub mod parsed_document;
pub mod parsed_mail;
pub mod pdf_postprocess;
pub mod parser_eml;
pub mod parser_msg;
pub mod parser_pdf;
pub mod paths;
pub mod render_context;
pub mod render_document_html;
pub mod render_document_md;
pub mod render_html;
pub mod render_md;
pub mod runtime_home;
pub mod sanitize;
pub mod scanner;
pub mod ui;
pub mod warnings;

pub use cli::{Cli, OutputFormat};
pub use error::{Mail2llmError, Result};
pub use model::{
    Attachment, AttachmentPayload, BodyKind, BodyOrigin, HeaderField, InlineResource, Mailbox,
    MessageBody, MessageFormat, MessageHeaders, NormalizedMessage, SelectedBody, StyledRun,
    TextStyle,
};
pub use model_document::{DocumentFormat, NormalizedDocument};
pub use overwrite::{OverwriteMode, WriteOutcome};
pub use parsed_document::ParsedDocument;
pub use parsed_mail::{parse_mail, ParsedMail};
pub use parser_eml::parse_eml;
pub use parser_msg::parse_msg;
pub use parser_pdf::{parse_pdf, parse_pdf_bytes};
pub use paths::MailOutputPaths;
pub use render_context::{build_image_ref_map, ImageRefMap};
pub use render_document_html::{
    doc_html_output_path, render_message as render_document_html_message,
};
pub use render_document_md::{
    doc_md_output_path, render_message as render_document_markdown_message,
};
pub use render_html::{html_output_path, render_message as render_html_message};
pub use render_md::{
    md_output_path, render_message as render_markdown_message, MarkdownRenderOptions,
};
pub use sanitize::{sanitize_mail_html, SanitizeResult};
pub use scanner::{MailFileKind, ScanOptions, ScanResult, ScanWarning, ScannedMailFile};
pub use warnings::{ConversionWarning, WarningCode, WarningSeverity};
