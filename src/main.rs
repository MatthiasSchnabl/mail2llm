use clap::Parser;
use mail2llm::{Cli, Mail2llmError};

fn main() {
    let cli = Cli::parse();
    if let Err(err) = mail2llm::cli::run(cli) {
        eprintln!("Error: {err}");
        let code = match &err {
            Mail2llmError::InputNotFound { .. } => 2,
            Mail2llmError::RunHadFailures { .. } => 1,
            _ => 1,
        };
        std::process::exit(code);
    }
}
