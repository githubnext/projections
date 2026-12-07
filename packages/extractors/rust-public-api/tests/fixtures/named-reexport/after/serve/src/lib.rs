//! What `facade::serve` re-exports, from private modules.

mod limit;
mod listen;

pub use limit::Limiter;
pub use listen::Listener;

/// Serves on `port`.
pub fn serve(port: u16) -> Limiter {
    Limiter { max: usize::from(port) }
}
