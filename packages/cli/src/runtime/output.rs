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
        // The last byte cut off, once anything is.
        let mut cut: Option<u8> = None;
        let mut buffer = [0; 8192];
        while let Ok(count) = pipe.read(&mut buffer) {
            if count == 0 {
                break;
            }
            kept.extend(&buffer[..count]);
            if kept.len() > keep {
                if cut.is_none() {
                    file = log.as_deref().and_then(|path| fs::File::create(path).ok()).map(|file| (file, 0));
                }
                let excess: Vec<u8> = kept.drain(..kept.len() - keep).collect();
                cut = excess.last().copied().or(cut);
                spill(&excess, &mut file);
            }
        }
        let kept: Vec<u8> = kept.into();
        let Some(last) = cut else {
            return kept;
        };
        spill(&kept, &mut file);
        let marker = match (&file, &log) {
            (Some(_), Some(path)) => format!("[earlier output omitted; all of it is in {}]\n", path.display()),
            _ => "[earlier output omitted]\n".to_owned(),
        };
        let mut marked = marker.into_bytes();
        marked.extend_from_slice(from_a_boundary(&kept, last == b'\n'));
        marked
    })
}

/// `kept`, the end of a longer output: whole when it begins a line (`at_line_start`), else from the line after the
/// first newline in it or, when none follows, after its first whitespace, so it never begins inside a word whose start
/// was cut off, such as a URL's userinfo without the `scheme://` that marks it as one. With nothing after either (no
/// whitespace, or only a final newline), none of it is kept: all of it is that word.
fn from_a_boundary(kept: &[u8], at_line_start: bool) -> &[u8] {
    if at_line_start {
        return kept;
    }
    let after = |at: Option<usize>| at.filter(|at| at + 1 < kept.len()).map(|at| at + 1);
    let start = after(kept.iter().position(|byte| *byte == b'\n'))
        .or_else(|| after(kept.iter().position(u8::is_ascii_whitespace)))
        .unwrap_or(kept.len());
    &kept[start..]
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

#[cfg(test)]
mod tests {
    /// What [`super::read_tail`] keeps of `written`, at most `keep` bytes of it, with no log.
    fn kept(written: &str, keep: usize) -> String {
        let pipe = Box::new(std::io::Cursor::new(written.as_bytes().to_vec()));
        String::from_utf8(super::read_tail(pipe, keep, None).join().unwrap()).unwrap()
    }

    #[test]
    fn a_long_stderr_cut_inside_a_url_s_userinfo_keeps_none_of_it() {
        // One line longer than what is kept, whose cut falls inside a URL's password: kept from there, it would begin
        // with the end of the password and no `https://` to mark it as one.
        let keep = 4096;
        let url = "https://user:pj-canary-0123456789-pj-canary@example.test/x";
        let line = format!("{url}{} the end\n", "y".repeat(keep - url.len() + 20));
        assert_eq!(kept(&line, keep), "[earlier output omitted]\nthe end\n");
        // With no whitespace after the cut, or only a final newline, all that is kept is the end of that word: none of it.
        let ys = "y".repeat(keep - url.len() + 20);
        assert_eq!(kept(&format!("{url}{ys}"), keep), "[earlier output omitted]\n");
        assert_eq!(kept(&format!("{url}{}\n", &ys[1..]), keep), "[earlier output omitted]\n");
        // Cut inside a line, it is kept from the next line; cut where one begins, from that line.
        assert_eq!(
            kept(&format!("{}\nlast\n", "a".repeat(keep)), keep),
            "[earlier output omitted]\nlast\n"
        );
        let lines = format!("{}\n{}\n", "a".repeat(10), "b".repeat(keep - 1));
        assert_eq!(kept(&lines, keep), format!("[earlier output omitted]\n{}\n", "b".repeat(keep - 1)));
        assert_eq!(kept("short\n", keep), "short\n");
    }
}
