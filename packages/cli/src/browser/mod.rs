//! An installed Chrome, Chromium or Microsoft Edge, driven headless over the
//! Chrome DevTools Protocol with a minimal client. Nothing is downloaded or
//! bundled: the browser is the person's own, found with `--browser`,
//! `PROJECTIONS_BROWSER` or the usual install locations.
//!
//! On Unix the protocol runs over `--remote-debugging-pipe` (NUL-delimited JSON
//! on file descriptors 3 and 4), so no port is opened that another local user
//! could connect to. Windows can't pass extra descriptors with the standard
//! library, so there the browser listens on an ephemeral loopback port that it
//! writes to the private profile's `DevToolsActivePort`, and the client speaks
//! WebSocket to it. The browser runs in its own process group (Unix) or Job
//! Object (Windows) and is stopped with every process it started, and its
//! temporary profile removed, on every exit path.
//!
//! Only a few browsers start at once on the machine (`gate`), one that aborts
//! while starting is started once more, and a [`Pool`] lets several renders share
//! one browser, each [`Page`] in its own browser context.

mod base64;
mod connection;
mod gate;
mod locate;
mod output;
mod page;
mod pool;
mod session;
mod switches;
#[cfg(unix)]
mod unix;
mod websocket;

use std::{
    ffi::OsStr,
    path::Path,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

pub use base64::{base64_decode, base64_encode};
pub use connection::Commands;
pub use locate::{examining, find};
pub use page::Page;
pub use pool::Pool;
pub use session::{Browser, ProtocolError};

/// Whether this process runs as root on Linux, where Chrome refuses to start with its sandbox, which the CLI only turns
/// off when asked to (see [`Sandbox`]).
#[cfg(target_os = "linux")]
pub fn as_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(target_os = "linux"))]
pub fn as_root() -> bool {
    false
}

/// The environment variable that turns the browser's sandbox off when set to `1` (or `true`).
pub const NO_SANDBOX_VARIABLE: &str = "PROJECTIONS_BROWSER_NO_SANDBOX";

/// The locale the browser draws in unless asked for another (`LaunchOptions::locale`).
pub const ENGLISH: &str = "en-US";

/// Printed once, on standard error, when a browser is started without its sandbox.
pub const NO_SANDBOX_WARNING: &str = "projections: warning: the browser's sandbox is off (--browser-no-sandbox or PROJECTIONS_BROWSER_NO_SANDBOX): custom renderers from the repository run without the browser's process isolation";

/// How to opt in to running the browser without its sandbox, for messages.
pub const NO_SANDBOX_OPT_IN: &str = "pass --browser-no-sandbox or set PROJECTIONS_BROWSER_NO_SANDBOX=1";

/// Warns, once per process, when a browser starts without its sandbox.
fn warn_without_sandbox(sandbox: Sandbox) {
    static WARNED: std::sync::Once = std::sync::Once::new();
    if sandbox == Sandbox::Off {
        WARNED.call_once(|| eprintln!("{NO_SANDBOX_WARNING}"));
    }
}

/// How to get past a browser that refused to start as root with its sandbox, from its `output`; empty otherwise.
fn root_hint(sandbox: Sandbox, output: &str) -> String {
    match (sandbox, as_root() && output.contains("--no-sandbox")) {
        (Sandbox::On, true) => format!(
            "\nChrome won't run as root with its sandbox on. Run projections as a regular user or, where a container or virtual machine is itself the isolation, turn the sandbox off: {NO_SANDBOX_OPT_IN}. Custom renderers from the repository then run without the browser's process isolation"
        ),
        _ => String::new(),
    }
}

/// What `projections doctor` says about the browser's sandbox, after the browser's path; nothing when all is well.
pub fn sandbox_caveat(sandbox: Sandbox) -> Option<String> {
    match (sandbox, as_root()) {
        (Sandbox::Off, _) => Some(format!(
            "runs without its sandbox ({NO_SANDBOX_VARIABLE}): custom renderers from the repository run without the browser's process isolation"
        )),
        (Sandbox::On, true) => Some(format!(
            "can't draw --png images or run the renderer checks in projections check as root with its sandbox on, and Chrome won't start as root with it. Run projections as a regular user or, where a container or virtual machine is itself the isolation, {NO_SANDBOX_OPT_IN}: custom renderers from the repository then run without the browser's process isolation"
        )),
        (Sandbox::On, false) => None,
    }
}

/// Whether the browser runs with its sandbox. It is on unless the person turns it off; the CLI never does on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sandbox {
    #[default]
    On,
    /// `--no-sandbox`: what the browser runs, custom renderers included, isn't isolated from the rest of the machine.
    Off,
}

impl Sandbox {
    /// Off when `no_sandbox` (`--browser-no-sandbox`) is passed or `PROJECTIONS_BROWSER_NO_SANDBOX` is `1` or `true`;
    /// on otherwise.
    pub fn chosen(no_sandbox: bool) -> Self {
        Self::choose(no_sandbox, std::env::var_os(NO_SANDBOX_VARIABLE).as_deref())
    }

    /// Off only when the variable is set, without the flag: for commands that have no `--browser-no-sandbox`.
    pub fn from_environment() -> Self {
        Self::chosen(false)
    }

    fn choose(no_sandbox: bool, variable: Option<&OsStr>) -> Self {
        let opted_in = variable
            .and_then(OsStr::to_str)
            .is_some_and(|value| value.trim() == "1" || value.trim().eq_ignore_ascii_case("true"));
        if no_sandbox || opted_in { Sandbox::Off } else { Sandbox::On }
    }
}

/// The largest protocol message accepted, enough for a full-size screenshot.
const MAX_MESSAGE_BYTES: usize = 256 * 1024 * 1024;
const STDERR_TAIL_BYTES: usize = 4096;

/// How the client reaches the browser's DevTools endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// `--remote-debugging-pipe` on descriptors 3 and 4 (Unix only).
    Pipe,
    /// `--remote-debugging-port=0` on loopback, discovered from the private profile.
    Port,
}

impl Default for Transport {
    fn default() -> Self {
        if cfg!(unix) { Transport::Pipe } else { Transport::Port }
    }
}

/// What the browser is launched with.
pub struct LaunchOptions<'a> {
    pub executable: &'a Path,
    pub transport: Transport,
    /// The window size, in CSS pixels.
    pub width: u32,
    pub height: u32,
    /// Device pixels per CSS pixel in every frame, including out-of-process ones (sandboxed renderer frames).
    pub scale: f64,
    pub sandbox: Sandbox,
    /// The BCP 47 locale the browser draws in (`--lang`, `--accept-lang`); none for English, `en-US`.
    pub locale: Option<&'a str>,
    /// How long the browser may take to start and answer its DevTools connection: the caller's own budget. A cold
    /// start (the first since boot, its files not yet cached or scanned) takes several times a warm one, and far longer
    /// on a loaded machine; a browser that exits fails at once whatever this allows.
    pub startup: Duration,
    /// Cancels waits (for example on Ctrl+C), so the browser is still stopped.
    pub cancel: Arc<AtomicBool>,
}

#[cfg(test)]
mod tests;
