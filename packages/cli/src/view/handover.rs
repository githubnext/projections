//! Handing a viewer's listening socket to the one that replaces it in place (one an earlier version started without
//! running projections' code, or with other switches), so its port is never free. The replacement asks the running viewer for it
//! (`POST TOKEN/control/handover`, with the control key); the viewer passes it a descriptor of its listening socket and
//! carries on serving until it is told to stop. The socket is then held by both, and the port stays bound throughout:
//! nothing else can take it and catch the token a reloading or restored page sends, so the replacement keeps the token
//! and the open pages carry on. On Unix the descriptor goes over a Unix socket in an owner-only temporary directory of
//! the replacement's (`SCM_RIGHTS`); on Windows the viewer duplicates the socket for the replacement's process
//! (`WSADuplicateSocketW`) and answers with what the replacement makes its own descriptor from. A viewer hands its
//! socket to one replacement at a time: another asking while that one's process runs is refused ([`HandedOver`]), so
//! two never serve one URL, and one that failed and exited doesn't keep the next from replacing it.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpListener},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use axum::http::StatusCode;
use serde_json::Value;

use super::{Shared, client, registry::Record};

/// The control endpoint, after the token, that hands the socket over.
pub(super) const HANDOVER: &str = "/control/handover";
/// How long the replacement waits for the running viewer to hand its socket over.
const HANDOVER_LIMIT: Duration = Duration::from_secs(10);

/// A running viewer's listening socket, handed to the one replacing it, with the token it serves.
#[derive(Debug)]
pub struct Handover {
    pub listener: TcpListener,
    pub token: String,
}

/// Why a viewer refused a handover: it handed its socket to another replacement, whose process still runs.
#[derive(Debug)]
pub struct HandedOver;

impl std::fmt::Display for HandedOver {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("The viewer already handed its socket to another viewer replacing it")
    }
}

impl std::error::Error for HandedOver {}

/// Asks the viewer `record` names for its listening socket, for this process to serve on in its place. The viewer
/// keeps serving until it is stopped. An error leaves it as it was: it can't hand over (an earlier version's viewer),
/// what came back isn't its socket, or it handed it to another replacement already ([`HandedOver`]).
pub async fn take(record: &Record) -> Result<Handover> {
    let (port, token) = record.address().context("The viewer's record names no port")?;
    let listener = platform::receive(record).await?;
    let address = listener.local_addr().context("What the viewer handed over isn't a socket")?;
    ensure!(
        address == SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        "The viewer handed over a socket at {address}, not its own"
    );
    Ok(Handover { listener, token })
}

/// The control request a replacement sends, and what an error answer says.
async fn request(record: &Record, input: &Value) -> Result<Value> {
    let path = HANDOVER.trim_start_matches('/');
    let response = client::request(record.endpoint(), "POST", path, Some(input), HANDOVER_LIMIT).await?;
    let answer = response.json().unwrap_or(Value::Null);
    if response.status == StatusCode::CONFLICT.as_u16() {
        return Err(HandedOver.into());
    }
    ensure!(
        response.status == 200,
        "{}",
        answer["diagnostics"][0]["message"].as_str().map_or_else(
            || format!("The viewer didn't hand over its socket ({})", response.status),
            str::to_owned
        )
    );
    Ok(answer)
}

/// A viewer's side of a handover: a second descriptor of its listening socket, and the process it last handed it to.
pub(super) struct Spare {
    listener: Option<TcpListener>,
    successor: Option<u32>,
}

impl Spare {
    pub(super) fn new(listener: TcpListener) -> Self {
        Self {
            listener: Some(listener),
            successor: None,
        }
    }

    /// Drops the descriptor, as the viewer stops, so its port is free once its server ends.
    pub(super) fn close(&mut self) {
        self.listener = None;
    }
}

/// Hands this viewer's listening socket (its second descriptor of it) to the process the request `input` names, as
/// [`HANDOVER`] asks; the answer to send it. The viewer keeps serving until it is stopped, and refuses another
/// replacement while the process it handed the socket to runs.
pub(super) fn give(shared: &Shared, input: &Value) -> Result<Value, (StatusCode, String)> {
    let pid = input["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok())
        .filter(|pid| *pid != 0)
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "Name the process to hand it to".to_owned()))?;
    let mut spare = shared.listener.lock().unwrap_or_else(|e| e.into_inner());
    let Some(listener) = &spare.listener else {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "The viewer is stopping".to_owned()));
    };
    if spare.successor.is_some_and(super::registry::process_alive) {
        return Err((StatusCode::CONFLICT, HandedOver.to_string()));
    }
    let answer = platform::give(listener, pid, input)
        .map_err(|error| (StatusCode::BAD_REQUEST, format!("The viewer can't hand over its socket: {error:#}")))?;
    spare.successor = Some(pid);
    Ok(answer)
}

#[cfg(unix)]
mod platform {
    use std::{
        io,
        mem::{size_of, zeroed},
        net::TcpListener,
        os::{
            fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
            unix::{
                fs::PermissionsExt,
                net::{UnixListener, UnixStream},
            },
        },
        path::Path,
    };

    use anyhow::{Context, Result, bail, ensure};
    use serde_json::{Value, json};

    use super::{HANDOVER_LIMIT, Record, request};

    /// The replacement's temporary directory's mode: only its owner can reach the Unix socket in it.
    const OWNER_ONLY: u32 = 0o700;
    /// The Unix socket's name in the replacement's temporary directory: short, since a Unix socket's whole path is
    /// limited to about a hundred bytes.
    const SOCKET_NAME: &str = "s";
    /// A control message buffer with room for one descriptor, aligned as `cmsghdr` needs.
    type Control = [u64; 8];
    /// Receives a descriptor close-on-exec at once, where the system can.
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    const RECEIVE_CLOSE_ON_EXEC: libc::c_int = libc::MSG_CMSG_CLOEXEC;
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    )))]
    const RECEIVE_CLOSE_ON_EXEC: libc::c_int = 0;

    /// Opens a Unix socket in a new owner-only temporary directory, asks the viewer to send its listening socket
    /// there, and takes it.
    pub(super) async fn receive(record: &Record) -> Result<TcpListener> {
        let directory = tempfile::Builder::new()
            .prefix("projections-")
            .permissions(std::fs::Permissions::from_mode(OWNER_ONLY))
            .tempdir()
            .context("Cannot make a directory for the handover")?;
        let path = directory.path().join(SOCKET_NAME);
        let socket = UnixListener::bind(&path).with_context(|| format!("Cannot listen at {}", path.display()))?;
        socket.set_nonblocking(true)?;
        let path = path.to_str().context("The handover's directory isn't Unicode")?;
        request(record, &json!({"socket": path, "pid": std::process::id()})).await?;
        // The viewer connected and sent the socket before it answered, so neither waits.
        let (stream, _) = socket.accept().context("The viewer didn't send its socket")?;
        Ok(TcpListener::from(receive_descriptor(&stream)?))
    }

    /// Sends `listener` to the Unix socket the request names, the replacement's.
    pub(super) fn give(listener: &TcpListener, _pid: u32, input: &Value) -> Result<Value> {
        let path = Path::new(input["socket"].as_str().context("Name the Unix socket to send it to")?);
        ensure!(path.is_absolute(), "The Unix socket's path isn't absolute");
        let stream = UnixStream::connect(path).with_context(|| format!("Cannot reach {}", path.display()))?;
        stream.set_write_timeout(Some(HANDOVER_LIMIT))?;
        send_descriptor(&stream, listener.as_raw_fd())?;
        Ok(json!({"handedOver": true}))
    }

    /// A message of one byte (a message carries control data only with some) and an empty control buffer.
    fn message(byte: &mut [u8; 1], io: &mut libc::iovec, control: &mut Control) -> libc::msghdr {
        *io = libc::iovec {
            iov_base: byte.as_mut_ptr().cast(),
            iov_len: byte.len(),
        };
        // SAFETY: `msghdr` is plain data; every pointer is set below.
        let mut message: libc::msghdr = unsafe { zeroed() };
        message.msg_iov = io;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message
    }

    /// The control data's length for one descriptor.
    fn descriptor_length() -> u32 {
        // SAFETY: arithmetic on a size.
        unsafe { libc::CMSG_LEN(size_of::<RawFd>() as u32) }
    }

    fn send_descriptor(stream: &UnixStream, descriptor: RawFd) -> io::Result<()> {
        let (mut byte, mut io, mut control) = ([0u8], unsafe { zeroed() }, Control::default());
        let mut message = message(&mut byte, &mut io, &mut control);
        // SAFETY: the control buffer has room for one descriptor's header and data (`Control`), and is aligned for it.
        unsafe {
            message.msg_controllen = libc::CMSG_SPACE(size_of::<RawFd>() as u32) as _;
            let header = libc::CMSG_FIRSTHDR(&message);
            (*header).cmsg_level = libc::SOL_SOCKET;
            (*header).cmsg_type = libc::SCM_RIGHTS;
            (*header).cmsg_len = descriptor_length() as _;
            libc::CMSG_DATA(header).cast::<RawFd>().write_unaligned(descriptor);
            if libc::sendmsg(stream.as_raw_fd(), &message, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    fn receive_descriptor(stream: &UnixStream) -> Result<OwnedFd> {
        let (mut byte, mut io, mut control) = ([0u8], unsafe { zeroed() }, Control::default());
        let mut message = message(&mut byte, &mut io, &mut control);
        message.msg_controllen = size_of::<Control>() as _;
        // SAFETY: `message` points at live buffers of the lengths it gives.
        if unsafe { libc::recvmsg(stream.as_raw_fd(), &mut message, libc::MSG_DONTWAIT | RECEIVE_CLOSE_ON_EXEC) } < 0 {
            return Err(io::Error::last_os_error()).context("The viewer's socket didn't arrive");
        }
        // SAFETY: the kernel filled the control buffer up to `msg_controllen`; the header is checked before its data
        // is read.
        let descriptor = unsafe {
            let header = libc::CMSG_FIRSTHDR(&message);
            let one = !header.is_null()
                && (*header).cmsg_level == libc::SOL_SOCKET
                && (*header).cmsg_type == libc::SCM_RIGHTS
                && (*header).cmsg_len as u32 == descriptor_length();
            if !one || message.msg_flags & libc::MSG_CTRUNC != 0 {
                bail!("The viewer sent no socket");
            }
            OwnedFd::from_raw_fd(libc::CMSG_DATA(header).cast::<RawFd>().read_unaligned())
        };
        // Not inherited by what this process starts (renderer builds, extractors). Where it can't be received so
        // (macOS), nothing is started meanwhile: a replacement takes the socket before it starts its service.
        // SAFETY: `descriptor` is open and this process's.
        if unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
            return Err(io::Error::last_os_error()).context("Cannot keep the socket from child processes");
        }
        Ok(descriptor)
    }
}

#[cfg(windows)]
mod platform {
    use std::{
        io,
        mem::size_of,
        net::TcpListener,
        os::windows::io::{AsRawSocket, FromRawSocket},
    };

    use anyhow::{Context, Result};
    use serde_json::{Value, json};
    use windows_sys::Win32::Networking::WinSock::{
        FROM_PROTOCOL_INFO, INVALID_SOCKET, SOCKET, WSA_FLAG_NO_HANDLE_INHERIT, WSA_FLAG_OVERLAPPED, WSADATA, WSADuplicateSocketW,
        WSAGetLastError, WSAPROTOCOL_INFOW, WSASocketW, WSAStartup,
    };

    use super::{Record, request};

    /// The Windows Sockets version this asks for: 2.2.
    const WINSOCK_VERSION: u16 = 0x0202;

    /// Asks the viewer to duplicate its listening socket for this process, and makes it this process's own.
    pub(super) async fn receive(record: &Record) -> Result<TcpListener> {
        let answer = request(record, &json!({"pid": std::process::id()})).await?;
        let bytes = unhex(answer["protocolInfo"].as_str().unwrap_or_default())
            .filter(|bytes| bytes.len() == size_of::<WSAPROTOCOL_INFOW>())
            .context("The viewer didn't send its socket")?;
        let mut info = WSAPROTOCOL_INFOW::default();
        // SAFETY: `info` is plain data, exactly as long as `bytes`.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), (&raw mut info).cast::<u8>(), bytes.len()) };
        let mut data = WSADATA::default();
        // SAFETY: Windows Sockets counts each start; this process uses sockets until it exits.
        unsafe { WSAStartup(WINSOCK_VERSION, &mut data) };
        // SAFETY: `info` came from `WSADuplicateSocketW` for this process. The flags are those `std` creates sockets with.
        let socket = unsafe {
            WSASocketW(
                FROM_PROTOCOL_INFO,
                FROM_PROTOCOL_INFO,
                FROM_PROTOCOL_INFO,
                &info,
                0,
                WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT,
            )
        };
        if socket == INVALID_SOCKET {
            return Err(error()).context("Cannot take the viewer's socket");
        }
        // SAFETY: `socket` is open and this process's alone to close.
        Ok(unsafe { TcpListener::from_raw_socket(socket as _) })
    }

    /// Duplicates `listener` for the process `pid`.
    pub(super) fn give(listener: &TcpListener, pid: u32, _input: &Value) -> Result<Value> {
        let mut info = WSAPROTOCOL_INFOW::default();
        // SAFETY: `listener` is an open socket and `info` is room for the answer.
        if unsafe { WSADuplicateSocketW(listener.as_raw_socket() as SOCKET, pid, &mut info) } != 0 {
            return Err(error()).context("Cannot duplicate the socket");
        }
        // SAFETY: `info` is plain data, initialized whole.
        let bytes = unsafe { std::slice::from_raw_parts((&raw const info).cast::<u8>(), size_of::<WSAPROTOCOL_INFOW>()) };
        Ok(json!({"protocolInfo": bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>()}))
    }

    fn error() -> io::Error {
        // SAFETY: reads this thread's last Windows Sockets error.
        io::Error::from_raw_os_error(unsafe { WSAGetLastError() })
    }

    /// `hex` as bytes, when it is pairs of hex digits.
    fn unhex(hex: &str) -> Option<Vec<u8>> {
        if !hex.len().is_multiple_of(2) {
            return None;
        }
        (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
            .collect()
    }
}
