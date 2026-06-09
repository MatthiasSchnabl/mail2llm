//! Install/data directory for default interactive paths (`MAIL2LLM_HOME`).

use std::env;
use std::path::PathBuf;

const INPUT_DIR: &str = "local_samples";
const OUTPUT_DIR: &str = "local_out";

/// User install folder (e.g. `...\mail2llm\Program`), set by `scripts/setup-program.ps1`.
pub fn runtime_home() -> Option<PathBuf> {
    env::var_os("MAIL2LLM_HOME").map(PathBuf::from)
}

/// Default input path for the interactive wizard.
pub fn default_input_path() -> String {
    default_data_path(INPUT_DIR)
}

/// Default output path for the interactive wizard.
pub fn default_output_path() -> String {
    default_data_path(OUTPUT_DIR)
}

fn default_data_path(subdir: &str) -> String {
    runtime_home()
        .map(|home| home.join(subdir).display().to_string())
        .unwrap_or_else(|| subdir.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn env_lock() -> MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn defaults_are_relative_without_home() {
        let _lock = env_lock();
        env::remove_var("MAIL2LLM_HOME");
        assert_eq!(default_input_path(), "local_samples");
        assert_eq!(default_output_path(), "local_out");
    }

    #[test]
    fn defaults_resolve_under_mail2llm_home() {
        let _lock = env_lock();
        env::set_var("MAIL2LLM_HOME", r"C:\mail2llm\Program");
        assert_eq!(default_input_path(), r"C:\mail2llm\Program\local_samples");
        assert_eq!(default_output_path(), r"C:\mail2llm\Program\local_out");
        env::remove_var("MAIL2LLM_HOME");
    }
}
