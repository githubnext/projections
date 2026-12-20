//! What a shared summary keeps of a message behind a failed tool: its own words, never the tool's message, which ends
//! with what the tool wrote.

/// `message` without its cause's message, `next`: nothing when it is that message, and only what comes before it when it
/// ends with `: ` and it.
pub(super) fn own_words(message: String, next: Option<String>) -> String {
    let message = message.trim();
    let Some(said) = next else {
        return message.to_owned();
    };
    let said = said.trim();
    if message == said {
        return String::new();
    }
    message
        .strip_suffix(said)
        .and_then(|before| before.strip_suffix(": "))
        .unwrap_or(message)
        .trim()
        .to_owned()
}

/// `message` without `whole`, a failed tool's whole message, which ends with what it wrote: cut back to where it starts, at
/// the message's start or after a `: ` or `(`, wherever it does. A message that quotes only part of what the tool wrote
/// is the author's own text, as in every SDK.
pub(super) fn without(message: &str, whole: &str) -> String {
    if !whole.is_empty() {
        for (at, _) in message.match_indices(whole) {
            let before = &message[..at];
            if before.is_empty() || before.ends_with(": ") || before.ends_with('(') {
                return before.trim_end_matches([' ', '\t', '\n', ':', '(']).to_owned();
            }
        }
    }
    message.to_owned()
}

#[cfg(test)]
mod tests {
    use crate::Failed;

    #[test]
    fn a_message_that_holds_a_failed_tool_s_message_shares_none_of_its_text() {
        let tool = crate::Failure {
            message: "/bin/sh exited with exit code 3".into(),
            stdout: vec![],
            stderr: b"Authorization: Bearer s3cr3t\n".to_vec(),
        };
        let failed = anyhow::Error::new(tool);
        let whole = failed.to_string();
        let error = failed.context(whole.clone()).context("Building failed");
        assert_eq!(Failed::of(&error).summary, "Building failed: /bin/sh exited with exit code 3");
        let tool = crate::Failure {
            message: "/bin/sh exited with exit code 3".into(),
            stdout: vec![],
            stderr: b"Authorization: Bearer s3cr3t\n".to_vec(),
        };
        let embedded = anyhow::Error::new(tool);
        let embedded = embedded.context(format!("Building failed ({whole}) again"));
        assert_eq!(Failed::of(&embedded).summary, "Building failed: /bin/sh exited with exit code 3");
    }

    #[test]
    fn what_a_tool_wrote_cuts_back_only_a_message_that_holds_its_whole_message() {
        let failed = || {
            anyhow::Error::new(crate::Failure {
                message: "/bin/sh exited with exit code 3".into(),
                stdout: vec![],
                stderr: b"e\n".to_vec(),
            })
        };
        let error = failed().context("Reading the schema");
        assert_eq!(Failed::of(&error).summary, "Reading the schema: /bin/sh exited with exit code 3");
        // Quoting part of what it wrote is the author's own text.
        let quoted = failed().context("Reading the schema (it said e)");
        assert_eq!(
            Failed::of(&quoted).summary,
            "Reading the schema (it said e): /bin/sh exited with exit code 3"
        );
    }
}
