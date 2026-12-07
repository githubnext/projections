//! Reading a supervised process's output: stdout bounded, counting past the
//! bound to say how much was written, and stderr of any length, its end kept
//! and all of it written to a log.

use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    sync::mpsc,
    thread,
};

/// What a stdout reader kept, why it failed if it did, and, when the process
/// wrote more than it may, how much, if no more than it counted.
type Bounded = (Vec<u8>, Option<String>, Option<Option<u64>>);

/// The most of a process's stderr its log keeps.
const LOG_LIMIT: u64 = 256 * 1024 * 1024;

/// Reads `pipe` to its end on a thread, keeping at most `maximum` bytes. Past
/// them it counts on, discarding, up to `drain` bytes, so the failure can say
/// how much was written; past those, or on a read failure, it stops and tells
/// `sender`, so the process is stopped. Returns what it kept, why it failed and,
/// on overflow, the bytes written if it counted them all.
pub(super) fn read_bounded(
    mut pipe: Box<dyn Read + Send>,
    maximum: usize,
    drain: usize,
    sender: mpsc::Sender<&'static str>,
) -> thread::JoinHandle<Bounded> {
    thread::spawn(move || {
        let mut output = Vec::new();
        let mut written = 0u64;
        let mut buffer = [0; 8192];
        loop {
            let count = match pipe.read(&mut buffer) {
                Ok(count) => count,
                Err(error) => {
                    let _ = sender.send("Process output reader failed");
                    return (output, Some(error.to_string()), None);
                }
            };
            if count == 0 {
                if written > maximum as u64 {
                    return (
                        output,
                        Some(format!("Process output exceeded {maximum} bytes")),
                        Some(Some(written)),
                    );
                }
                return (output, None, None);
            }
            written += count as u64;
            if written > drain as u64 {
                let _ = sender.send("Process output exceeded its byte limit");
                return (output, Some(format!("Process output exceeded {maximum} bytes")), Some(None));
            }
            if written <= maximum as u64 {
                output.extend_from_slice(&buffer[..count]);
            }
        }
    })
}

/// Reads `pipe` to its end on a thread, however much it writes, keeping its
/// last `keep` bytes. Once it has written more, everything it writes goes to
/// `log` (up to [`LOG_LIMIT`]) too, and what's kept starts by saying where.
pub(super) fn read_tail(mut pipe: Box<dyn Read + Send>, keep: usize, log: Option<PathBuf>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut kept = std::collections::VecDeque::<u8>::new();
        let mut file: Option<(fs::File, u64)> = None;
        let mut cut = false;
        let mut buffer = [0; 8192];
        while let Ok(count) = pipe.read(&mut buffer) {
            if count == 0 {
                break;
            }
            kept.extend(&buffer[..count]);
            if kept.len() > keep {
                if !cut {
                    cut = true;
                    file = log.as_deref().and_then(|path| fs::File::create(path).ok()).map(|file| (file, 0));
                }
                let excess: Vec<u8> = kept.drain(..kept.len() - keep).collect();
                spill(&excess, &mut file);
            }
        }
        let kept: Vec<u8> = kept.into();
        if !cut {
            return kept;
        }
        spill(&kept, &mut file);
        let marker = match (&file, &log) {
            (Some(_), Some(path)) => format!("[earlier output omitted; all of it is in {}]\n", path.display()),
            _ => "[earlier output omitted]\n".to_owned(),
        };
        // From the start of a line, where one begins in what's kept.
        let start = kept
            .iter()
            .position(|byte| *byte == b'\n')
            .filter(|newline| newline + 1 < kept.len())
            .map_or(0, |newline| newline + 1);
        let mut marked = marker.into_bytes();
        marked.extend_from_slice(&kept[start..]);
        marked
    })
}

/// Writes `bytes` to the log `file`, if any, up to [`LOG_LIMIT`] in all.
fn spill(bytes: &[u8], file: &mut Option<(fs::File, u64)>) {
    let Some((log, written)) = file else { return };
    let room = LOG_LIMIT.saturating_sub(*written) as usize;
    let _ = log.write_all(&bytes[..bytes.len().min(room)]);
    if bytes.len() > room && room > 0 {
        let _ = log.write_all(b"\n[log truncated]\n");
    }
    *written += bytes.len() as u64;
}
