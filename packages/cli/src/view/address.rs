//! The viewer's address, kept per project: the port it last listened on and its session token. The port is kept for
//! good, so a viewer that restarts (after `projections view stop`, its idle exit, a crash or a reboot) listens where the
//! last one did when it is free. The token isn't: every viewer that starts has a new one, so a link stops working when
//! its viewer stops. A page reloaded, restored or opened from a bookmark sends the token before any script of the
//! viewer's can check who answers, so whoever took the freed port meanwhile (another user on the machine) would catch
//! a reused one. The one exception is a viewer started with `--trust` replacing a running one in place, at its port
//! while that viewer still holds it: it keeps that viewer's token, so the pages open on it carry on. It lives beside
//! the record in the per-user cache (`views/<key>.address.json`, owner-only in an owner-only directory), never in the
//! repository. `projections view stop --rotate` forgets it.

use std::path::{Path, PathBuf};

use anyhow::Result;
use rand::RngCore;
use serde_json::{Value, json};

/// Where a project's viewer listens, and the token every path starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    /// 0 for any free port.
    pub port: u16,
    pub token: String,
}

impl Address {
    fn json(&self) -> Value {
        json!({"format": "projections.viewer-address", "version": 1, "port": self.port, "token": self.token})
    }

    fn parse(value: &Value) -> Option<Self> {
        if value["format"] != "projections.viewer-address" || value["version"] != 1 {
            return None;
        }
        let token = value["token"].as_str().filter(|token| valid_token(token))?.to_owned();
        Some(Self {
            port: u16::try_from(value["port"].as_u64()?).ok()?,
            token,
        })
    }
}

/// The token a viewer that starts on `port` serves: the token of the viewer it replaces in place (`replacing`, one
/// started with `--trust` replacing one without, at that viewer's port), whose pages are open on it; else a new one.
/// Never one a stopped viewer served: a page reopened at its link would hand it to whoever took the freed port.
pub fn token_for(replacing: Option<(u16, &str)>, port: u16) -> String {
    match replacing.filter(|(at, _)| *at == port && port != 0) {
        Some((_, token)) => token.to_owned(),
        None => new_token(),
    }
}

/// What a viewer's proof (`GET /proof?challenge=…`) signs before the challenge, so the proof is good for nothing else.
pub const PROOF_CONTEXT: &str = "projections-viewer-proof\n";
/// The shortest and longest challenge a proof is made for, in hex digits: at least 128 bits, so one isn't guessed ahead.
pub const PROOF_CHALLENGE_DIGITS: std::ops::RangeInclusive<usize> = 32..=128;

/// The viewer's proof that it holds `token`, for a page or CLI about to send it the token (`GET /proof?challenge=C`,
/// which needs no token): HMAC-SHA256 keyed by the token over [`PROOF_CONTEXT`] and the asker's challenge, in hex. The
/// token goes only to a server whose proof matches, so a process that took the port after the viewer stopped never
/// gets it. `None` for a challenge that isn't [`PROOF_CHALLENGE_DIGITS`] hex digits.
pub fn proof(token: &str, challenge: &str) -> Option<String> {
    let hex = PROOF_CHALLENGE_DIGITS.contains(&challenge.len()) && challenge.bytes().all(|byte| byte.is_ascii_hexdigit());
    hex.then(|| hex_bytes(&hmac_sha256(token.as_bytes(), format!("{PROOF_CONTEXT}{challenge}").as_bytes())))
}

/// A fresh challenge for [`proof`]: random, the fewest digits it takes.
pub fn new_challenge() -> String {
    new_token()[..*PROOF_CHALLENGE_DIGITS.start()].to_owned()
}

/// HMAC-SHA256 (RFC 2104) of `message` keyed by `key`.
fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    const BLOCK: usize = 64;
    const INNER: u8 = 0x36;
    const OUTER: u8 = 0x5c;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |with: u8| block.map(|byte| byte ^ with);
    let inner = Sha256::new().chain_update(pad(INNER)).chain_update(message).finalize();
    Sha256::new().chain_update(pad(OUTER)).chain_update(inner).finalize().into()
}

/// Bytes in lowercase hex.
fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A new random session token: 256 bits, as 64 lowercase hex digits.
pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether `token` is one [`new_token`] makes: anything else in the file is ignored, and a new one is made.
fn valid_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The address file of the project `project` of the repository at `root`, under `base`.
pub fn path_in(base: &Path, root: &Path, project: &str) -> PathBuf {
    base.join("views")
        .join(format!("{}.address.json", super::registry::key(root, project)))
}

fn path(root: &Path) -> Result<PathBuf> {
    Ok(path_in(&crate::cache::base()?, root, crate::project::prefix()))
}

/// The address kept for `root`, when there is one that only this user can read.
pub fn read(root: &Path) -> Option<Address> {
    let file = path(root).ok()?;
    if !private_file(&file) {
        return None;
    }
    Address::parse(&serde_json::from_slice(&std::fs::read(file).ok()?).ok()?)
}

/// Keeps `address` for `root`, replacing any earlier one.
pub fn write(root: &Path, address: &Address) -> Result<()> {
    super::registry::write_private(&path(root)?, &address.json())
}

/// Forgets the address kept for `root`; whether there was one.
pub fn forget(root: &Path) -> bool {
    path(root).is_ok_and(|file| std::fs::remove_file(file).is_ok())
}

/// Whether `file` is a regular file (not a link) that only the current user can read or write: a token or key another
/// user could read or plant is never used.
pub(super) fn private_file(file: &Path) -> bool {
    let Ok(metadata) = std::fs::symlink_metadata(file) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        metadata.uid() == unsafe { libc::geteuid() } && metadata.mode() & 0o077 == 0
    }
    // Windows per-user directories such as %LOCALAPPDATA% are private by their ACLs.
    #[cfg(not(unix))]
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proof_is_the_tokens_hmac_of_the_challenge() {
        // RFC 4231, test case 2.
        assert_eq!(
            hex_bytes(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // A key longer than the block is hashed first (RFC 4231, test case 6).
        assert_eq!(
            hex_bytes(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
        // The page's check (`host/inspector`'s viewer proof test) expects this value for the same token and challenge.
        let fixed = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            hex_bytes(&hmac_sha256(b"ab12", format!("{PROOF_CONTEXT}{fixed}").as_bytes())),
            "cd93c26d7535683215295eaeb9b2b69fed1e4244412cc11b8b4ddc94c4dc7b10"
        );
        let challenge = new_challenge();
        assert_eq!(
            proof("ab12", &challenge),
            Some(hex_bytes(&hmac_sha256(b"ab12", format!("{PROOF_CONTEXT}{challenge}").as_bytes())))
        );
        assert_ne!(proof("ab12", &challenge), proof("ab13", &challenge));
        assert_ne!(
            proof("ab12", &challenge),
            proof("ab12", &new_challenge()),
            "each challenge has its own proof"
        );
        // Too short, too long or not hex: no proof.
        for length in [0, 3, 129] {
            assert_eq!(proof("ab12", &challenge.repeat(5)[..length]), None, "{length}");
        }
        assert_eq!(proof("ab12", &challenge.replace(|_: char| true, "g")), None);
    }

    #[test]
    fn addresses_round_trip_and_reject_other_documents() {
        let address = Address {
            port: 4100,
            token: new_token(),
        };
        assert_eq!(Address::parse(&address.json()), Some(address.clone()));
        for token in ["", "ab12", &"A".repeat(64), &"0".repeat(63), "../x"] {
            let mut value = address.json();
            value["token"] = json!(token);
            assert_eq!(Address::parse(&value), None, "{token}");
        }
        let mut value = address.json();
        value["port"] = json!(70000);
        assert_eq!(Address::parse(&value), None);
        assert_eq!(Address::parse(&json!({"format": "projections.viewer"})), None);
        // An earlier version's file, which also says when its token was made, still gives its port.
        let mut earlier = address.json();
        earlier["issued"] = json!(1_800_000_000);
        assert_eq!(Address::parse(&earlier), Some(address));
    }

    #[test]
    fn a_token_is_reused_only_by_a_viewer_replacing_a_running_one_in_place() {
        let running = new_token();
        // A viewer started with --trust replacing a running one at its port keeps its token: its pages are open.
        assert_eq!(token_for(Some((4100, &running)), 4100), running);
        // Any other start (after an idle exit, a stop, a crash, or fresh) has a new one, at the kept port too; so does a
        // replacement at another port, or at any free one.
        for (replacing, port) in [
            (None, 4100),
            (Some((4100, running.as_str())), 4300),
            (Some((0, running.as_str())), 0),
        ] {
            let fresh = token_for(replacing, port);
            assert!(valid_token(&fresh));
            assert_ne!(fresh, running, "{replacing:?} at {port}");
        }
        assert_ne!(token_for(None, 4100), token_for(None, 4100));
    }

    #[test]
    fn each_project_keeps_its_own_address_beside_its_record() {
        let base = Path::new("/cache");
        let root = Path::new("/src/a");
        let address = path_in(base, root, "");
        assert_ne!(address, path_in(base, root, "sub"));
        assert_eq!(address.parent(), super::super::registry::path_in(base, root, "").parent());
        assert_ne!(address, super::super::registry::path_in(base, root, ""));
    }

    #[cfg(unix)]
    #[test]
    fn only_an_owner_only_file_is_read() {
        use std::os::unix::fs::PermissionsExt;
        let directory = std::env::temp_dir().join(format!("viewer-address-{}", new_token()));
        std::fs::create_dir_all(&directory).unwrap();
        let file = directory.join("a.address.json");
        crate::create_file(&file, b"{}").unwrap();
        assert!(private_file(&file));
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!private_file(&file), "another user could read the token");
        let link = directory.join("link.json");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(!private_file(&link));
        let _ = std::fs::remove_dir_all(directory);
    }
}
