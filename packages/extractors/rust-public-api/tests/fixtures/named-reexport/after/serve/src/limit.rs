/// Caps how many connections are open at once.
pub struct Limiter {
    pub max: usize,
}

impl Limiter {
    pub fn check(&self, open: usize) -> bool {
        open < self.max
    }
}
