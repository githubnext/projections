//! Colour in text the CLI writes for a person: whether to style it, by the
//! conventions command-line tools share, and the styles it uses.
//!
//! Colour is on for a terminal and off otherwise (a pipe, a file, CI's log
//! capture), and the environment overrides that as most tools let it:
//! `FORCE_COLOR` (even empty, as Node reads it) or `CLICOLOR_FORCE` turn it on
//! anywhere (`FORCE_COLOR=0` or `false` doesn't), then [`NO_COLOR`](https://no-color.org) or `TERM=dumb`
//! turn it off. Forcing wins, as it does for Node and for clap, whose help and
//! errors the CLI also prints.

use std::io::IsTerminal;

/// SGR codes for each tone: green, yellow, red and dim.
const PASS_CODE: &str = "32";
const WARN_CODE: &str = "33";
const FAIL_CODE: &str = "31";
const MUTED_CODE: &str = "2";
/// Resets every style.
const RESET: &str = "\x1b[0m";

/// What a piece of text means, which its colour says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Passed: green.
    Pass,
    /// A warning: yellow.
    Warn,
    /// Failed: red.
    Fail,
    /// Context that asks nothing of the reader (an excepted violation): dim.
    Muted,
}

impl Tone {
    /// The tone of an enforcement: `pass`, `warn` or `fail` (anything else is a failure).
    pub fn of_enforcement(enforcement: &str) -> Tone {
        match enforcement {
            "pass" => Tone::Pass,
            "warn" => Tone::Warn,
            _ => Tone::Fail,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Tone::Pass => PASS_CODE,
            Tone::Warn => WARN_CODE,
            Tone::Fail => FAIL_CODE,
            Tone::Muted => MUTED_CODE,
        }
    }
}

/// Styles text in its tone's colour, or leaves it plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    enabled: bool,
}

impl Paint {
    /// Plain text, for anything but a person's terminal.
    pub const PLAIN: Paint = Paint { enabled: false };
    /// ANSI colour.
    pub const COLOUR: Paint = Paint { enabled: true };

    /// Colour for standard output, as the process's environment and terminal decide.
    pub fn stdout() -> Paint {
        Paint {
            enabled: enabled(
                &|name| std::env::var_os(name).map(|value| value.to_string_lossy().into_owned()),
                std::io::stdout().is_terminal(),
            ),
        }
    }

    /// `text` in `tone`.
    pub fn paint(self, tone: Tone, text: &str) -> String {
        if self.enabled && !text.is_empty() {
            format!("\x1b[{}m{text}{RESET}", tone.code())
        } else {
            text.to_owned()
        }
    }
}

/// Whether to colour text written to a terminal (`terminal`) or not, given the
/// environment (`var` reads a variable): see the module's rules.
pub fn enabled(var: &dyn Fn(&str) -> Option<String>, terminal: bool) -> bool {
    let set = |name: &str| var(name).filter(|value| !value.is_empty());
    let forced =
        var("FORCE_COLOR").is_some_and(|value| value != "0" && value != "false") || set("CLICOLOR_FORCE").is_some_and(|value| value != "0");
    if forced {
        return true;
    }
    if set("NO_COLOR").is_some() || var("TERM").as_deref() == Some("dumb") {
        return false;
    }
    terminal
}

#[cfg(test)]
mod tests {
    use super::{Paint, Tone, enabled};

    fn with(vars: &[(&str, &str)], terminal: bool) -> bool {
        enabled(
            &|name| vars.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned()),
            terminal,
        )
    }

    #[test]
    fn colour_follows_the_terminal_unless_the_environment_forces_or_refuses_it() {
        assert!(with(&[], true));
        assert!(!with(&[], false));
        assert!(with(&[("FORCE_COLOR", "1")], false));
        assert!(
            with(&[("FORCE_COLOR", ""), ("NO_COLOR", "1")], false),
            "an empty FORCE_COLOR forces colour, as Node reads it"
        );
        assert!(with(&[("CLICOLOR_FORCE", "1")], false));
        assert!(!with(&[("FORCE_COLOR", "0")], false));
        assert!(!with(&[("FORCE_COLOR", "false")], false));
        assert!(!with(&[("NO_COLOR", "1")], true));
        assert!(with(&[("NO_COLOR", "")], true), "an empty NO_COLOR is unset");
        assert!(!with(&[("TERM", "dumb")], true));
        assert!(with(&[("NO_COLOR", "1"), ("FORCE_COLOR", "1")], false), "forcing wins");
    }

    #[test]
    fn plain_paint_leaves_text_as_it_is() {
        assert_eq!(Paint::PLAIN.paint(Tone::Fail, "fail"), "fail");
        assert_eq!(Paint::COLOUR.paint(Tone::Fail, "fail"), "\x1b[31mfail\x1b[0m");
        assert_eq!(Paint::COLOUR.paint(Tone::Muted, ""), "");
    }
}
