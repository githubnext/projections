//! A prepare step's command, read only from its argument list: a shell script is opaque
//! (`.decisions/0217-shell-strings-are-never-parsed.md`).

use super::basename;

/// A step's command, its argument list; None for an empty one or one that runs a shell's script (`sh -c`, `bash -lc`,
/// `cmd /c`), which explore doesn't read, so it can't tell what that step does.
pub(in crate::explore) fn command(run: &[String]) -> Option<&[String]> {
    (!run.is_empty() && !script(run)).then_some(run)
}

/// Whether a step runs a shell's script: a POSIX shell (`sh`, `bash`, `zsh`, `dash`, `ksh`) given a short option that
/// holds `c` (`-c`, `-lc`), or `cmd` given `/c` or `/k`, anywhere among its arguments. One given only to the script
/// counts too, which leaves that step opaque rather than misread.
fn script(run: &[String]) -> bool {
    let Some((program, arguments)) = run.split_first() else {
        return false;
    };
    let program = basename(program).to_ascii_lowercase();
    let program = program.strip_suffix(".exe").unwrap_or(&program);
    match program {
        "sh" | "bash" | "zsh" | "dash" | "ksh" => arguments
            .iter()
            .any(|argument| argument.starts_with('-') && !argument.starts_with("--") && argument.contains('c')),
        "cmd" => arguments
            .iter()
            .any(|argument| argument.eq_ignore_ascii_case("/c") || argument.eq_ignore_ascii_case("/k")),
        _ => false,
    }
}
