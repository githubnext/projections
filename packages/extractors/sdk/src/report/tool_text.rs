//! What a shared summary keeps of a message behind a failed tool: its own words, never the tool's message, which ends
//! with what the tool wrote.

/// The marks besides white space that may separate a message's own words from its cause's message.
const SEPARATORS: [char; 4] = [':', ';', ',', '-'];

/// `message` without its cause's message, `next`, when it ends with it whole, after nothing or a separator (white space,
/// `:`, `;`, `,` or `-`): the chain says it next. What's left loses its trailing separators. Words that only end as the
/// cause's message does are the author's own.
pub(super) fn own_words(message: String, next: Option<String>) -> String {
    let message = message.trim();
    let said = next.unwrap_or_default();
    let said = said.trim();
    let separator = |character: char| character.is_whitespace() || SEPARATORS.contains(&character);
    match message.strip_suffix(said) {
        Some(before) if !said.is_empty() && before.chars().next_back().is_none_or(separator) => {
            before.trim_end_matches(separator).to_owned()
        }
        _ => message.to_owned(),
    }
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
    fn a_message_that_ends_with_its_cause_s_whole_message_says_only_its_own_words() {
        let failed = || {
            anyhow::Error::new(crate::Failure {
                message: "/bin/sh exited with exit code 3".into(),
                stdout: vec![],
                stderr: b"token=s3cr3t\n".to_vec(),
                words: Vec::new(),
            })
        };
        for separator in [" - ", "\n", "; ", " ", ": "] {
            let error = failed();
            let whole = error.to_string();
            let error = error.context(format!("build failed{separator}{whole}"));
            assert_eq!(
                Failed::of(&error).summary,
                "build failed: /bin/sh exited with exit code 3",
                "{separator:?}"
            );
        }
        // Words that only end as a cause's message does are the author's own.
        assert_eq!(
            super::own_words("Reading the schema".into(), Some("a".into())),
            "Reading the schema"
        );
    }

    #[test]
    fn a_message_that_holds_a_failed_tool_s_message_shares_none_of_its_text() {
        let tool = crate::Failure {
            message: "/bin/sh exited with exit code 3".into(),
            stdout: vec![],
            stderr: b"Authorization: Bearer s3cr3t\n".to_vec(),
            words: Vec::new(),
        };
        let failed = anyhow::Error::new(tool);
        let whole = failed.to_string();
        let error = failed.context(whole.clone()).context("Building failed");
        assert_eq!(Failed::of(&error).summary, "Building failed: /bin/sh exited with exit code 3");
        let tool = crate::Failure {
            message: "/bin/sh exited with exit code 3".into(),
            stdout: vec![],
            stderr: b"Authorization: Bearer s3cr3t\n".to_vec(),
            words: Vec::new(),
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
                words: Vec::new(),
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
