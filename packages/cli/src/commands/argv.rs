//! `projections init --command`'s argument: the extractor's command, as the argv the definition holds.

use anyhow::{Result, bail};
use serde_json::{Value, json};

/// `--command`'s argv: a JSON array of strings, its program first. A shell command line in its place is suggested back
/// as one, split at its spaces, only when it is plain words: no quotes, operators, expansions or leading assignment.
pub(super) fn command_argv(text: &str) -> Result<Value> {
    if let Ok(argv) = serde_json::from_str::<Vec<String>>(text)
        && !argv.is_empty()
    {
        return Ok(json!(argv));
    }
    let plain = text
        .chars()
        .all(|c| c.is_whitespace() || c.is_alphanumeric() || "_./:@%+,=-".contains(c));
    let words: Vec<&str> = text.split_whitespace().collect();
    let example = match words.first() {
        Some(program) if plain && !program.contains('=') => serde_json::to_string(&words)?,
        _ => r#"["ruby","tools/flags.rb"]"#.to_owned(),
    };
    bail!("--command takes the extractor's command as a JSON array of strings, its program first, for example --command '{example}'")
}
