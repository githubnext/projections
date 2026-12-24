//! Whether remote use is on: chosen, configured, or, for a host, followed from whether `gh` is signed in.

use serde_json::{Value, json};

use super::{Permit, gh};
use crate::runtime::Runner;

/// Whether remote use is on: chosen with `--remote[=on|off|auto]`, the user configuration's `remote`, or the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Remote {
    /// Not chosen: the configuration's, else [`Remote::Auto`] for a host and off otherwise.
    #[default]
    Unset,
    On,
    Off,
    /// On when the GitHub CLI is signed in to the checkout's GitHub host ([`gh_signed_in`]), and not offline.
    Auto,
}

/// Whether the GitHub CLI is signed in to the host of `runner`'s `origin`: `gh auth token`, which reads gh's own
/// configuration and keyring and reaches no network, so it is said nowhere. False without a GitHub `origin`.
pub fn gh_signed_in(runner: &Runner) -> bool {
    let Ok((host, _)) = crate::ci_artifacts::origin(runner) else {
        return false;
    };
    let Ok(root) = runner.repository_root() else {
        return false;
    };
    let Ok(environment) = crate::pull_request::github_environment(runner, &[super::GH_OVERRIDE]) else {
        return false;
    };
    let program = super::gh_program(&environment);
    // Not a network access: the permit only lets the process runner start gh.
    gh(
        runner,
        &Permit(()),
        &program,
        &["auth", "token", "--hostname", &host],
        &root,
        &environment,
        SIGNED_IN_TIMEOUT_MS,
    )
    .is_ok()
}

/// How long asking `gh` whether it is signed in may take.
const SIGNED_IN_TIMEOUT_MS: u64 = 10_000;

impl Runner {
    /// The network use `remote` (`--remote`), the user configuration and the default allow. The configuration's
    /// `remote` (`true`, `false` or `"auto"`, or its deprecated `ci`) applies when `remote` is unset, and else remote use
    /// is [`Remote::Auto`] for a host (`hosting`) and off otherwise. Its `"network": "off"` turns the
    /// network off.
    pub fn configured_network(&self, remote: Remote, hosting: bool) -> super::Policy {
        let configured = |name: &str| {
            self.repository_root().ok().and_then(|root| {
                crate::workspaces::config()
                    .ok()
                    .and_then(|config| crate::workspaces::setting(&config, &root, name))
            })
        };
        let offline = configured("network") == Some(json!("off"));
        let choice = match remote {
            Remote::Unset => match configured("remote") {
                Some(Value::Bool(true)) => Remote::On,
                Some(Value::Bool(false)) => Remote::Off,
                Some(Value::String(text)) if text == "auto" => Remote::Auto,
                _ if configured("ci") == Some(json!(true)) => {
                    super::ci_deprecated("the configuration's \"ci\"");
                    Remote::On
                }
                _ if hosting => Remote::Auto,
                _ => Remote::Off,
            },
            chosen => chosen,
        };
        let remote = match choice {
            Remote::On => true,
            Remote::Auto => !offline && !super::offline() && gh_signed_in(self),
            Remote::Off | Remote::Unset => false,
        };
        super::Policy { remote, offline }
    }
}
