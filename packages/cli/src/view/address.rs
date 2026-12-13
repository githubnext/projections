//! The viewer's address, kept per project: the port it last listened on and its session token, so a viewer that
//! restarts (after `projections view stop`, its idle exit or a reboot) serves the same URL and a person's open tab or
//! app pane, which keeps asking at it, finds it again. The port is kept for good; the token is reused only by a viewer
//! that starts within [`TOKEN_REUSE`] of its making, so a link seen once (in a browser's history, a log or a
//! screenshot) doesn't outlive every restart. A running viewer, and one replacing it, keep their token however old it
//! is, so ending a disclosed link at once still takes `--rotate`. It lives beside the record in the per-user cache
//! (`views/<key>.address.json`, owner-only in an owner-only directory), never in the repository.
//! `projections view stop --rotate` forgets it, so the next viewer has a new token at once and every earlier link stops
//! working.

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use rand::RngCore;
use serde_json::{Value, json};

/// How long after its token was made a viewer that starts reuses it: long enough that the pages a person keeps open
/// through a working day's restarts (an idle exit, `projections view stop`, `--trust` replacing a viewer) reconnect,
/// short enough that a link seen once doesn't work for good. A viewer that started within it keeps its token while it
/// runs, since its open pages hold it; the next one to start after it makes a new one, at the same port.
pub const TOKEN_REUSE: Duration = Duration::from_secs(24 * 60 * 60);

/// Where a project's viewer listens, and the token every path starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    /// 0 for any free port.
    pub port: u16,
    pub token: String,
    /// When the token was made, in seconds since the Unix epoch; 0 when unknown (an earlier version's file), which is
    /// too long ago to reuse.
    pub issued: u64,
}

impl Address {
    fn json(&self) -> Value {
        json!({"format": "projections.viewer-address", "version": 1, "port": self.port, "token": self.token, "issued": self.issued})
    }

    /// Whether a viewer that starts at `now` (seconds since the Unix epoch) may serve this token again: it was made
    /// less than [`TOKEN_REUSE`] ago. One made in the future (a clock set back) is never reused.
    pub fn reusable(&self, now: u64) -> bool {
        self.issued <= now && now - self.issued < TOKEN_REUSE.as_secs()
    }

    fn parse(value: &Value) -> Option<Self> {
        if value["format"] != "projections.viewer-address" || value["version"] != 1 {
            return None;
        }
        let token = value["token"].as_str().filter(|token| valid_token(token))?.to_owned();
        Some(Self {
            port: u16::try_from(value["port"].as_u64()?).ok()?,
            token,
            issued: value["issued"].as_u64().unwrap_or(0),
        })
    }
}

/// The token a viewer that starts at `now` on `port` serves, and when it was made. A token is served again only at the
/// port it was served at, since open pages keep asking there: at another, a new one, or whoever takes the freed port
/// (another user on the machine) would catch the token from those pages. So: the token of the viewer it replaces, at
/// that viewer's port, whose pages are open now, dated when the kept one was if it is that one, else unknown (0, too
/// long ago to reuse again, so the replacement doesn't start the while afresh); else the kept one at the kept port
/// while it is [`reusable`](Address::reusable); else a new one, made now. Port 0 (any free one) always has a new one.
pub fn token_for(kept: Option<&Address>, replacing: Option<(u16, &str)>, port: u16, now: u64) -> (String, u64) {
    if let Some((_, token)) = replacing.filter(|(at, _)| *at == port && port != 0) {
        let issued = kept.filter(|kept| kept.token == token).map_or(0, |kept| kept.issued);
        return (token.to_owned(), issued);
    }
    match kept.filter(|kept| kept.port == port && port != 0 && kept.reusable(now)) {
        Some(kept) => (kept.token.clone(), kept.issued),
        None => (new_token(), now),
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

/// Now, in seconds since the Unix epoch, as [`Address::issued`] counts.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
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
            issued: 1_800_000_000,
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
        // An earlier version's file, which says nothing of when its token was made: its port is kept, its token isn't.
        let mut earlier = address.json();
        earlier.as_object_mut().unwrap().remove("issued");
        let earlier = Address::parse(&earlier).unwrap();
        assert_eq!((earlier.port, earlier.issued), (4100, 0));
        assert!(!earlier.reusable(address.issued));
    }

    #[test]
    fn a_kept_token_is_reused_only_for_a_while_after_it_was_made_and_only_at_its_port() {
        let day = TOKEN_REUSE.as_secs();
        let made = 1_800_000_000;
        let kept = Address {
            port: 4100,
            token: new_token(),
            issued: made,
        };
        // Within the while, at its port, the kept token, still dated when it was made.
        assert_eq!(token_for(Some(&kept), None, 4100, made + day - 1), (kept.token.clone(), made));
        // After it, or with a clock set back before it was made, a new one, made now.
        for now in [made + day, made + 10 * day, made - 1] {
            let (fresh, issued) = token_for(Some(&kept), None, 4100, now);
            assert_ne!(fresh, kept.token, "at {now}");
            assert_eq!(issued, now);
        }
        // At another port (its own was taken, or another was asked for), or any free one, a new one: open pages keep
        // asking at the old port, and whoever takes it would catch the token.
        for port in [4101, 0] {
            let (fresh, issued) = token_for(Some(&kept), None, port, made + 1);
            assert_ne!(fresh, kept.token, "at port {port}");
            assert_eq!(issued, made + 1);
        }
        // A viewer replacing a running one (one started with --trust) at its port keeps its token, whose pages are open,
        // with the date it was made: the while doesn't start again.
        assert_eq!(
            token_for(Some(&kept), Some((4100, &kept.token)), 4100, made + 2 * day),
            (kept.token.clone(), made)
        );
        // Replacing one whose token isn't the kept one, when it was made is unknown: kept, but never reused again.
        let (token, issued) = token_for(Some(&kept), Some((4200, "ab12")), 4200, made);
        assert_eq!((token.as_str(), issued), ("ab12", 0));
        assert_eq!(token_for(None, Some((4200, "ab12")), 4200, made), ("ab12".to_owned(), 0));
        // Replacing it at another port: a new one.
        let (fresh, _) = token_for(Some(&kept), Some((4100, &kept.token)), 4300, made);
        assert_ne!(fresh, kept.token);
        let (fresh, issued) = token_for(None, None, 4100, made);
        assert!(valid_token(&fresh));
        assert_eq!(issued, made);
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
