//! mail2llm – convert `.eml` and `.msg` files to Markdown and HTML.

pub mod assets;
pub mod cli;
pub mod model;
pub mod parser_eml;
pub mod parser_msg;
pub mod render_html;
pub mod render_md;
pub mod sanitize;
pub mod scanner;
pub mod warnings;

pub use cli::{Cli, OutputFormat};
pub use scanner::{MailFileKind, ScanOptions, ScanResult, ScanWarning, ScannedMailFile};
