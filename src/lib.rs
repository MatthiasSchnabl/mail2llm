//! mail2llm – convert `.eml` and `.msg` files to Markdown and HTML.

pub mod assets;
pub mod cli;
pub mod error;
pub mod html_to_md;
pub mod io_util;
pub mod limits;
pub mod model;
pub mod parsed_mail;
pub mod parser_eml;
pub mod parser_msg;
pub mod paths;
pub mod render_html;
pub mod render_md;
pub mod sanitize;
pub mod scanner;
pub mod warnings;

pub use cli::{Cli, OutputFormat};
pub use error::{Mail2llmError, Result};
pub use model::{
    Attachment, AttachmentPayload, BodyKind, BodyOrigin, HeaderField, InlineResource, Mailbox,
    MessageBody, MessageFormat, MessageHeaders, NormalizedMessage, SelectedBody, StyledRun,
    TextStyle,
};
pub use parsed_mail::{parse_mail, ParsedMail};
pub use parser_eml::parse_eml;
pub use parser_msg::parse_msg;
pub use paths::MailOutputPaths;
pub use render_html::{html_output_path, render_message as render_html_message};
pub use render_md::{md_output_path, render_message as render_markdown_message};
pub use sanitize::{sanitize_mail_html, SanitizeResult};
pub use scanner::{MailFileKind, ScanOptions, ScanResult, ScanWarning, ScannedMailFile};
pub use warnings::{ConversionWarning, WarningCode, WarningSeverity};
