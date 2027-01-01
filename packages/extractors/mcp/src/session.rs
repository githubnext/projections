//! A Model Context Protocol client session over stdio, just enough to list a server's surface: `initialize`, the
//! `notifications/initialized` that follows it, then each list method the server's capabilities declare, every page of
//! it. A server's own requests are answered as a client without roots, sampling or elicitation answers them. The
//! session ends as the protocol's stdio transport says: its input closes, then, if it hasn't exited, it is asked to
//! (`SIGTERM`), then stopped.
//!
//! The server stays in the extractor's own process group, which the runner supervises: it stops the whole group when
//! the extractor finishes, times out or is cancelled, so whatever the server started (a worker under `npx` or `uv run`
//! that outlives its launcher) stops with it, even when the extractor itself is killed.

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use projections_extractor_sdk::launch::{Start, launch};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ExitStatus, Stdio as Piped};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// The protocol version the session asks for. A server answers with the one it speaks, which the extraction records.
pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// The most pages a list may run to: a server whose cursors never end stops there, with an error.
pub const MAX_PAGES: usize = 1000;

/// The most of a server's stderr the session keeps: its end, which says why it failed.
pub const MAX_STDERR: usize = 32 * 1024;

/// Why the session starts the server, as the record of the programs the extractor started says it.
const PURPOSE: &str = "Listing the MCP server's surface";

/// How long the session waits for each step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// For the server to start and answer `initialize`: a first run may build it (`go run`, `cargo run`).
    pub startup: Duration,
    /// For each later request.
    pub request: Duration,
    /// For the server to exit once its input closes, and again once it is asked to.
    pub shutdown: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Timeouts {
            startup: Duration::from_secs(150),
            request: Duration::from_secs(30),
            shutdown: Duration::from_secs(3),
        }
    }
}

/// A JSON-RPC error a server answered a request with.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub method: String,
    pub code: i64,
    pub message: String,
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "The server answered {} with error {}: {}", self.method, self.code, self.message)
    }
}

impl std::error::Error for RpcError {}

/// JSON-RPC's code for a method the server doesn't have.
pub const METHOD_NOT_FOUND: i64 = -32601;

/// Requests and notifications to a server, whatever carries them: [`Stdio`] for a child process, or a stand-in.
pub trait Exchange {
    /// Sends `method` with `params` and returns the server's result; an error answer is an [`RpcError`].
    fn request(&mut self, method: &str, params: Value) -> Result<Value>;
    /// Sends the notification `method` with `params`.
    fn notify(&mut self, method: &str, params: Value) -> Result<()>;
}

/// What a server lists, as it lists them, in its order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Surface {
    /// The protocol version the server answered with.
    pub protocol_version: String,
    /// Its `serverInfo`: `name`, `version` and, optionally, `title`.
    pub server: Value,
    /// The capabilities it declared.
    pub capabilities: Value,
    /// What it tells a client's model about using it, if anything.
    pub instructions: Option<String>,
    pub tools: Vec<Value>,
    pub resources: Vec<Value>,
    pub resource_templates: Vec<Value>,
    pub prompts: Vec<Value>,
}

/// Initializes a session over `exchange` and lists every tool, resource, resource template and prompt the server
/// declares capabilities for. A list method the server turns out not to have lists nothing.
pub fn list(exchange: &mut dyn Exchange, client_version: &str) -> Result<Surface> {
    let initialized = exchange.request(
        "initialize",
        json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {"name": "projections", "version": client_version},
        }),
    )?;
    ensure!(
        initialized.is_object(),
        "The server answered initialize with {initialized}, not an object"
    );
    exchange.notify("notifications/initialized", json!({}))?;
    let capabilities = initialized.get("capabilities").cloned().unwrap_or_else(|| json!({}));
    let declares = |capability: &str| capabilities.get(capability).is_some_and(|value| !value.is_null());
    let mut surface = Surface {
        protocol_version: initialized["protocolVersion"].as_str().unwrap_or_default().to_owned(),
        server: initialized.get("serverInfo").cloned().unwrap_or(Value::Null),
        instructions: initialized["instructions"]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(str::to_owned),
        ..Surface::default()
    };
    if declares("tools") {
        surface.tools = pages(exchange, "tools/list", "tools")?;
    }
    if declares("resources") {
        surface.resources = pages(exchange, "resources/list", "resources")?;
        surface.resource_templates = pages(exchange, "resources/templates/list", "resourceTemplates")?;
    }
    if declares("prompts") {
        surface.prompts = pages(exchange, "prompts/list", "prompts")?;
    }
    surface.capabilities = capabilities;
    Ok(surface)
}

/// Every item of `field` that `method` lists, page by page while the server gives a cursor.
fn pages(exchange: &mut dyn Exchange, method: &str, field: &str) -> Result<Vec<Value>> {
    let mut items = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let params = match &cursor {
            Some(cursor) => json!({"cursor": cursor}),
            None => json!({}),
        };
        let page = match exchange.request(method, params) {
            Ok(page) => page,
            Err(error) if error.downcast_ref::<RpcError>().is_some_and(|error| error.code == METHOD_NOT_FOUND) && cursor.is_none() => {
                return Ok(items);
            }
            Err(error) => return Err(error),
        };
        let listed = page
            .get(field)
            .and_then(Value::as_array)
            .with_context(|| format!("The server answered {method} without a {field} array"))?;
        items.extend(listed.iter().cloned());
        match page.get("nextCursor").and_then(Value::as_str) {
            Some(next) if !next.is_empty() => {
                ensure!(
                    cursor.as_deref() != Some(next),
                    "The server answered {method} with the same cursor again"
                );
                cursor = Some(next.to_owned());
            }
            _ => return Ok(items),
        }
    }
    bail!("The server's {method} ran past {MAX_PAGES} pages")
}

/// What the server wrote that the session read.
enum Incoming {
    Message(Value),
    /// A line that isn't a JSON-RPC message: servers mustn't write anything else to stdout.
    Stray(String),
    /// More than the session may read.
    TooMuch,
    /// Its stdout closed.
    Closed,
}

/// A server running as a child process, spoken to over its stdin and stdout.
pub struct Stdio {
    child: Child,
    /// Its start in the record of the programs the extractor started, which says how it ended.
    start: Start,
    stdin: Option<ChildStdin>,
    incoming: Receiver<Incoming>,
    /// The end of what the server has written to stderr so far, kept as it arrives.
    stderr: Arc<Mutex<Vec<u8>>>,
    /// Says when its stderr closed.
    stderr_closed: Receiver<()>,
    next_id: u64,
    initialized: bool,
    timeouts: Timeouts,
    /// Lines on stdout that weren't messages, which the session skipped.
    pub strays: Vec<String>,
    /// The `notifications/message` log lines the server sent.
    pub logs: Vec<String>,
}

/// How a session ended.
#[derive(Debug)]
pub struct Finished {
    /// The end of what the server wrote to stderr.
    pub stderr: String,
    /// How it exited, or `None` when it had to be stopped.
    pub status: Option<ExitStatus>,
    /// Whether it exited once its input closed, as a stdio server should, or had to be asked to or stopped.
    pub stopped: Stopped,
}

/// How the server's process ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// It exited once its input closed.
    Exited,
    /// It exited once asked to (`SIGTERM`).
    Terminated,
    /// It had to be stopped (`SIGKILL`).
    Killed,
}

impl Stdio {
    /// Starts `argv` in `directory` with exactly `environment`, reading at most `limit` bytes of what it writes.
    pub fn start(
        argv: &[String],
        directory: &Path,
        environment: &BTreeMap<String, String>,
        limit: usize,
        timeouts: Timeouts,
    ) -> Result<Self> {
        ensure!(
            !argv.is_empty() && !argv[0].is_empty() && argv.iter().all(|part| !part.contains('\0')),
            "The server's command must be a nonempty argv without NULs"
        );
        let (mut child, start) = launch(&argv[0], Some(PURPOSE))
            .args(&argv[1..])
            .current_dir(directory)
            .env_clear()
            .envs(environment)
            .stdin(Piped::piped())
            .stdout(Piped::piped())
            .stderr(Piped::piped())
            .spawn()
            .with_context(|| format!("Could not start {}", argv[0]))?;
        let stdin = child.stdin.take().context("Missing the server's stdin")?;
        let stdout = child.stdout.take().context("Missing the server's stdout")?;
        let diagnostics = child.stderr.take().context("Missing the server's stderr")?;
        let (incoming, received) = channel();
        thread::spawn(move || read_messages(stdout, limit, |message| incoming.send(message).is_ok()));
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let (closed, stderr_closed) = channel();
        let kept = Arc::clone(&stderr);
        thread::spawn(move || {
            read_tail(diagnostics, MAX_STDERR, &kept);
            let _ = closed.send(());
        });
        Ok(Stdio {
            child,
            start,
            stdin: Some(stdin),
            incoming: received,
            stderr,
            stderr_closed,
            next_id: 0,
            initialized: false,
            timeouts,
            strays: vec![],
            logs: vec![],
        })
    }

    fn send(&mut self, message: &Value) -> Result<()> {
        let stdin = self.stdin.as_mut().context("The server's input is closed")?;
        let mut line = serde_json::to_vec(message)?;
        line.push(b'\n');
        stdin
            .write_all(&line)
            .and_then(|()| stdin.flush())
            .context("The server stopped reading its input")
    }

    /// The next message, or why there is none by `deadline`.
    fn receive(&mut self, method: &str, deadline: Instant, timeout: Duration) -> Result<Value> {
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.incoming.recv_timeout(left) {
                Ok(Incoming::Message(message)) => return Ok(message),
                Ok(Incoming::Stray(line)) => self.strays.push(line),
                Ok(Incoming::TooMuch) => bail!("The server wrote more than the extraction may read while answering {method}"),
                Ok(Incoming::Closed) | Err(RecvTimeoutError::Disconnected) => {
                    bail!("The server exited before answering {method}")
                }
                Err(RecvTimeoutError::Timeout) => bail!("The server didn't answer {method} within {} s", timeout.as_secs()),
            }
        }
    }

    /// Answers a request the server sent: `ping`, and anything else as a method a client without roots, sampling or
    /// elicitation doesn't have.
    fn answer(&mut self, request: &Value) -> Result<()> {
        let id = request["id"].clone();
        let answer = if request["method"] == "ping" {
            json!({"jsonrpc": "2.0", "id": id, "result": {}})
        } else {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": METHOD_NOT_FOUND, "message": "projections lists the server's surface only"}})
        };
        self.send(&answer)
    }

    /// Ends the session: closes the server's input, waits for it to exit, asks it to (`SIGTERM`) if it hasn't, and
    /// stops it if it still hasn't. What the server started is the runner's to stop, with the extractor's process
    /// group (see the module).
    pub fn finish(mut self) -> Finished {
        drop(self.stdin.take());
        let grace = self.timeouts.shutdown;
        let (status, stopped) = match wait(&mut self.child, grace) {
            Some(status) => (Some(status), Stopped::Exited),
            None => {
                signal(&mut self.child, Signal::Terminate);
                match wait(&mut self.child, grace) {
                    Some(status) => (Some(status), Stopped::Terminated),
                    None => {
                        signal(&mut self.child, Signal::Kill);
                        let _ = self.child.wait();
                        (None, Stopped::Killed)
                    }
                }
            }
        };
        match (status, stopped) {
            (Some(status), Stopped::Exited) => self.start.ended(status),
            _ => self.start.stopped(),
        }
        // A process it started and left running can hold stderr open: what was read by then is kept.
        let _ = self.stderr_closed.recv_timeout(grace);
        let stderr = self.stderr.lock().map(|kept| kept.clone()).unwrap_or_default();
        Finished {
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
            status,
            stopped,
        }
    }
}

impl Exchange for Stdio {
    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let timeout = if self.initialized {
            self.timeouts.request
        } else {
            self.timeouts.startup
        };
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .with_context(|| format!("Could not send {method}"))?;
        let deadline = Instant::now() + timeout;
        loop {
            let message = self.receive(method, deadline, timeout)?;
            if let Some(name) = message.get("method").and_then(Value::as_str) {
                if message.get("id").is_some_and(|id| !id.is_null()) {
                    self.answer(&message)?;
                } else if name == "notifications/message" {
                    self.logs.push(log_line(&message["params"]));
                }
                continue;
            }
            if message.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            self.initialized = true;
            if let Some(error) = message.get("error") {
                return Err(RpcError {
                    method: method.to_owned(),
                    code: error["code"].as_i64().unwrap_or_default(),
                    message: error["message"].as_str().unwrap_or_default().to_owned(),
                }
                .into());
            }
            return message
                .get("result")
                .cloned()
                .ok_or_else(|| anyhow!("The server answered {method} without a result"));
        }
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }
}

/// A `notifications/message` log entry as a line: its level and its data.
fn log_line(params: &Value) -> String {
    let data = match &params["data"] {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    format!("{}: {data}", params["level"].as_str().unwrap_or("info"))
}

/// Reads newline-delimited messages from `pipe` into `deliver` until it closes, `deliver` stops taking them or more
/// than `limit` bytes arrive.
fn read_messages(pipe: impl Read, limit: usize, deliver: impl Fn(Incoming) -> bool) {
    let mut reader = BufReader::new(pipe);
    let mut read = 0usize;
    let mut line = Vec::new();
    loop {
        line.clear();
        let left = limit.saturating_sub(read) as u64;
        match (&mut reader).take(left + 1).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => {
                deliver(Incoming::Closed);
                return;
            }
            Ok(count) => {
                read += count;
                if read > limit {
                    deliver(Incoming::TooMuch);
                    return;
                }
            }
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let incoming = match serde_json::from_str::<Value>(text) {
            Ok(message) if message.is_object() => Incoming::Message(message),
            _ => Incoming::Stray(text.chars().take(200).collect()),
        };
        if !deliver(incoming) {
            return;
        }
    }
}

/// Everything `pipe` writes until it closes, into `kept` as it arrives, keeping only the last `maximum` bytes.
fn read_tail(mut pipe: impl Read, maximum: usize, kept: &Mutex<Vec<u8>>) {
    let mut buffer = [0; 8192];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(count) => {
                let Ok(mut kept) = kept.lock() else { return };
                kept.extend_from_slice(&buffer[..count]);
                if kept.len() > maximum {
                    let excess = kept.len() - maximum;
                    kept.drain(..excess);
                }
            }
        }
    }
}

/// How often a shutdown checks whether the server has exited.
const POLL: Duration = Duration::from_millis(20);

/// The child's exit status once it exits within `grace`, or `None`.
fn wait(child: &mut Child, grace: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + grace;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(POLL);
    }
}

enum Signal {
    /// Ask the server to exit.
    Terminate,
    /// Stop the server.
    Kill,
}

#[cfg(unix)]
fn signal(child: &mut Child, signal: Signal) {
    match signal {
        Signal::Terminate => {
            let Ok(pid) = libc::pid_t::try_from(child.id()) else {
                return;
            };
            // SAFETY: `kill` only sends a signal, to the child this session started and hasn't reaped.
            unsafe {
                libc::kill(pid, libc::SIGTERM);
            }
        }
        Signal::Kill => {
            let _ = child.kill();
        }
    }
}

#[cfg(not(unix))]
fn signal(child: &mut Child, signal: Signal) {
    // Windows has no signal to ask a console process to exit, so a server that outlives its input is stopped.
    let (Signal::Terminate | Signal::Kill) = signal;
    let _ = child.kill();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A server stand-in: each request's answer in turn, and what it was sent.
    struct Scripted {
        answers: VecDeque<Result<Value, RpcError>>,
        sent: Vec<(String, Value)>,
    }

    impl Exchange for Scripted {
        fn request(&mut self, method: &str, params: Value) -> Result<Value> {
            self.sent.push((method.to_owned(), params));
            Ok(self.answers.pop_front().expect("an answer")?)
        }

        fn notify(&mut self, method: &str, params: Value) -> Result<()> {
            self.sent.push((method.to_owned(), params));
            Ok(())
        }
    }

    #[test]
    fn lists_what_the_capabilities_declare_page_by_page() {
        let mut server = Scripted {
            answers: VecDeque::from([
                Ok(
                    json!({"protocolVersion": "2025-06-18", "serverInfo": {"name": "notes", "version": "1"},
                    "capabilities": {"tools": {}, "prompts": {}}, "instructions": "Use search first."}),
                ),
                Ok(json!({"tools": [{"name": "a"}], "nextCursor": "2"})),
                Ok(json!({"tools": [{"name": "b"}]})),
                Err(RpcError {
                    method: "prompts/list".into(),
                    code: METHOD_NOT_FOUND,
                    message: "no".into(),
                }),
            ]),
            sent: vec![],
        };
        let surface = list(&mut server, "0.0.0").unwrap();
        assert_eq!(surface.tools, vec![json!({"name": "a"}), json!({"name": "b"})]);
        assert!(surface.prompts.is_empty() && surface.resources.is_empty());
        assert_eq!(surface.instructions.as_deref(), Some("Use search first."));
        let methods: Vec<&str> = server.sent.iter().map(|(method, _)| method.as_str()).collect();
        assert_eq!(
            methods,
            [
                "initialize",
                "notifications/initialized",
                "tools/list",
                "tools/list",
                "prompts/list"
            ]
        );
        assert_eq!(server.sent[3].1, json!({"cursor": "2"}));
    }

    #[test]
    fn a_cursor_that_repeats_fails() {
        let mut server = Scripted {
            answers: VecDeque::from([
                Ok(json!({"capabilities": {"tools": {}}})),
                Ok(json!({"tools": [], "nextCursor": "x"})),
                Ok(json!({"tools": [], "nextCursor": "x"})),
            ]),
            sent: vec![],
        };
        let error = list(&mut server, "0").unwrap_err().to_string();
        assert!(error.contains("same cursor again"), "{error}");
    }

    #[test]
    fn messages_are_read_line_by_line_within_the_limit() {
        let delivered = std::cell::RefCell::new(vec![]);
        let deliver = |incoming| {
            delivered.borrow_mut().push(match incoming {
                Incoming::Message(message) => format!("message {message}"),
                Incoming::Stray(line) => format!("stray {line}"),
                Incoming::TooMuch => "too much".to_owned(),
                Incoming::Closed => "closed".to_owned(),
            });
            true
        };
        read_messages("{\"id\":1}\nstarting up\n\n{\"id\":2}".as_bytes(), 1024, deliver);
        assert_eq!(
            *delivered.borrow(),
            ["message {\"id\":1}", "stray starting up", "message {\"id\":2}", "closed"]
        );
        delivered.borrow_mut().clear();
        read_messages("{\"id\":1}\n{\"id\":2}\n".as_bytes(), 12, deliver);
        assert_eq!(*delivered.borrow(), ["message {\"id\":1}", "too much"]);
    }
}
