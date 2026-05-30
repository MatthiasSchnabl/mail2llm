use anyhow::Result;
use clap::Parser;
use mail2llm::Cli;

fn main() -> Result<()> {
    let cli = Cli::parse();
    mail2llm::cli::run(cli)
}
