//! `projections init --command`'s argument: the extractor's command, as the argv the definition holds.

use anyhow::{Result, bail};
use serde_json::{Value, json};

/// `--command`'s argv: a JSON array of strings, its program first. Anything else gets a fixed example back, never the
/// text split into words: Projections doesn't read a shell command line
/// (`.decisions/0217-shell-strings-are-never-parsed.md`).
pub(super) fn command_argv(text: &str) -> Result<Value> {
    if let Ok(argv) = serde_json::from_str::<Vec<String>>(text)
        && !argv.is_empty()
    {
        return Ok(json!(argv));
    }
    bail!(
        r#"--command takes the extractor's command as a JSON array of strings, its program first, for example --command '["ruby","tools/flags.rb"]'"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_line_gets_the_fixed_example_never_its_own_words_split() {
        let message = command_argv("node tools/x.mjs").unwrap_err().to_string();
        assert!(message.contains(r#"--command '["ruby","tools/flags.rb"]'"#), "{message}");
        assert!(!message.contains("node") && !message.contains("tools/x.mjs"), "{message}");
        assert_eq!(command_argv(r#"["node","tools/x.mjs"]"#).unwrap(), json!(["node", "tools/x.mjs"]));
    }
}
