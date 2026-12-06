//! A server facade.

pub mod serve {
    /// Caps how many connections are open at once.
    pub struct Limiter {
        pub max: usize,
    }

    impl Limiter {
        pub fn check(&self, open: usize) -> bool {
            open < self.max
        }
    }

    /// Accepts connections.
    pub trait Listener {
        fn accept(&mut self) -> Option<u16>;
    }

    /// Serves on `port`.
    pub fn serve(port: u16) -> Limiter {
        Limiter { max: usize::from(port) }
    }
}

/// Stays in the facade.
pub fn version() -> &'static str {
    "0.1.0"
}
