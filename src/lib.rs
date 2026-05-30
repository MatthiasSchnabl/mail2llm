//! mail2llm – convert `.eml` and `.msg` files to Markdown and HTML.

pub mod assets;
pub mod cli;
pub mod html_to_md;
pub mod model;
pub mod parser_eml;
pub mod parser_msg;
pub mod render_html;
pub mod render_md;
pub mod sanitize;
pub mod scanner;
pub mod warnings;

pub use cli::{Cli, OutputFormat};
pub use model::{
    Attachment, BodyKind, BodyOrigin, HeaderField, InlineResource, Mailbox, MessageBody,
    MessageFormat, MessageHeaders, NormalizedMessage, SelectedBody, StyledRun, TextStyle,
};
pub use parser_eml::parse_eml;
pub use parser_msg::parse_msg;
pub use render_md::{md_output_path, render_message};
pub use scanner::{MailFileKind, ScanOptions, ScanResult, ScanWarning, ScannedMailFile};
pub use warnings::{ConversionWarning, WarningCode, WarningSeverity};
