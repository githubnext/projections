//! The tail of a browser's standard error, kept for failure messages.

use std::{
    io::Read,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use super::STDERR_TAIL_BYTES;

/// The last [`STDERR_TAIL_BYTES`] a browser wrote to its standard error, read on a thread of its own.
#[derive(Default)]
pub(super) struct Output {
    tail: Arc<Mutex<Vec<u8>>>,
    /// Whether the pipe has closed, all of it read.
    closed: Arc<AtomicBool>,
}

impl Output {
    /// Reads `pipe` until it closes, if there is one.
    pub(super) fn read(pipe: Option<impl Read + Send + 'static>) -> Self {
        let output = Self::default();
        let (tail, closed) = (output.tail.clone(), output.closed.clone());
        if let Some(mut pipe) = pipe {
            thread::spawn(move || {
                let mut buffer = [0; 4096];
                while let Ok(count @ 1..) = pipe.read(&mut buffer) {
                    let mut tail = tail.lock().unwrap_or_else(|error| error.into_inner());
                    tail.extend_from_slice(&buffer[..count]);
                    let excess = tail.len().saturating_sub(STDERR_TAIL_BYTES);
                    tail.drain(..excess);
                }
                closed.store(true, Ordering::SeqCst);
            });
        }
        output
    }

    /// Waits briefly for the rest of an exited browser's output, which a process it started may hold open.
    pub(super) fn drain(&self) {
        let until = Instant::now() + Duration::from_millis(500);
        while !self.closed.load(Ordering::SeqCst) && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// What has been read, trimmed.
    pub(super) fn text(&self) -> String {
        let tail = self.tail.lock().unwrap_or_else(|error| error.into_inner());
        String::from_utf8_lossy(&tail).trim().to_owned()
    }
}
