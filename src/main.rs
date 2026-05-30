use clap::Parser;
use console::style;
use mail2llm::{Cli, Mail2llmError};

fn main() {
    let cli = Cli::parse();
    if let Err(err) = mail2llm::cli::run(cli) {
        let msg = format!("Fehler: {err}");
        if console::Term::stdout().features().colors_supported() {
            eprintln!("{}", style(msg).red().bold());
        } else {
            eprintln!("{msg}");
        }
        let code = match &err {
            Mail2llmError::InputNotFound { .. } => 2,
            Mail2llmError::MissingCliArgument { .. } => 2,
            Mail2llmError::Cancelled => 130,
            Mail2llmError::RunHadFailures { .. } => 1,
            _ => 1,
        };
        std::process::exit(code);
    }
}
