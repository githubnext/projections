use anyhow::{Context, Result};

/// The shutdown requests the CLI honors: SIGINT and SIGTERM on Unix; Ctrl+C,
/// Ctrl+Break and console close on Windows.
pub struct Shutdown {
    #[cfg(unix)]
    interrupt: tokio::signal::unix::Signal,
    #[cfg(unix)]
    terminate: tokio::signal::unix::Signal,
    #[cfg(windows)]
    interrupt: tokio::signal::windows::CtrlC,
    #[cfg(windows)]
    terminate: tokio::signal::windows::CtrlBreak,
    #[cfg(windows)]
    close: tokio::signal::windows::CtrlClose,
}

impl Shutdown {
    pub fn new() -> Result<Self> {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            Ok(Self {
                interrupt: signal(SignalKind::interrupt()).context("Register SIGINT shutdown")?,
                terminate: signal(SignalKind::terminate()).context("Register SIGTERM shutdown")?,
            })
        }
        #[cfg(windows)]
        {
            use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close};
            Ok(Self {
                interrupt: ctrl_c().context("Register Ctrl+C shutdown")?,
                terminate: ctrl_break().context("Register Ctrl+Break shutdown")?,
                close: ctrl_close().context("Register console close shutdown")?,
            })
        }
        #[cfg(not(any(unix, windows)))]
        anyhow::bail!("Native shutdown support requires POSIX signals or Windows console events");
    }

    /// Waits for a shutdown request, and says which: an interrupt (SIGINT, Ctrl+C) or a request to terminate.
    pub async fn wait(mut self) -> Result<Signal> {
        #[cfg(unix)]
        let signal = tokio::select! {
            value = self.interrupt.recv() => value.map(|()| Signal::Interrupt),
            value = self.terminate.recv() => value.map(|()| Signal::Terminate),
        };
        #[cfg(windows)]
        let signal = tokio::select! {
            value = self.interrupt.recv() => value.map(|()| Signal::Interrupt),
            value = self.terminate.recv() => value.map(|()| Signal::Terminate),
            value = self.close.recv() => value.map(|()| Signal::Terminate),
        };
        #[cfg(not(any(unix, windows)))]
        let signal: Option<Signal> = None;
        signal.context("Native shutdown signal stream closed")
    }
}

/// A shutdown request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// SIGINT, or Ctrl+C.
    Interrupt,
    /// SIGTERM, Ctrl+Break or the console closing.
    Terminate,
}

impl Signal {
    /// The exit status a shell gives a process the signal stopped: 128 and the signal's number.
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Interrupt => 130,
            Self::Terminate => 143,
        }
    }
}

/// The shutdown request this process received, if any, as [`Signal::exit_code`] (0 for none).
static RECEIVED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The exit status for the shutdown request this process received, if it received one.
pub fn received_code() -> Option<u8> {
    Some(RECEIVED.load(std::sync::atomic::Ordering::SeqCst)).filter(|code| *code != 0)
}

/// Records that the process was asked to shut down with `signal`.
pub fn received(signal: Signal) {
    RECEIVED.store(signal.exit_code(), std::sync::atomic::Ordering::SeqCst);
}

/// A command stopped by a shutdown request before it finished: what it did, and the exit status to stop with. It
/// concludes nothing and writes nothing.
#[derive(Debug)]
pub struct Interrupted {
    pub message: String,
    pub code: u8,
}

impl Interrupted {
    /// `message` with the exit status of the request received (130 when none was recorded, as for an interrupt).
    pub fn new(message: impl Into<String>) -> Self {
        let code = match RECEIVED.load(std::sync::atomic::Ordering::SeqCst) {
            0 => Signal::Interrupt.exit_code(),
            code => code,
        };
        Self {
            message: message.into(),
            code,
        }
    }
}

impl std::fmt::Display for Interrupted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Interrupted {}
