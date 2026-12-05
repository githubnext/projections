//! Everything `inner` has, under this crate's paths.

pub use inner::*;

pub use inner::Command;

/// Hides `inner::parse` from the glob.
pub fn parse() -> Command {
    Command::new("facade")
}
