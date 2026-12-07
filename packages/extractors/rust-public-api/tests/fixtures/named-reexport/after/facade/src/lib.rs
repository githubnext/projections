//! A server facade.

pub mod serve {
    pub use serve::{serve, Limiter, Listener};
}

/// Stays in the facade.
pub fn version() -> &'static str {
    "0.1.0"
}
