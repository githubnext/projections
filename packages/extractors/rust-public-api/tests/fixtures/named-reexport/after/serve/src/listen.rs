/// Accepts connections.
pub trait Listener {
    fn accept(&mut self) -> Option<u16>;
}
