//! The builder crate behind `facade`.

pub mod builder;

pub use builder::Arg;

/// A command line's definition.
pub struct Command {
    name: String,
}

impl Command {
    pub fn new(name: &str) -> Self {
        Command { name: name.to_owned() }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Builds a value from parsed arguments.
pub trait FromArgs {
    fn from_args(command: &Command) -> Self;
}

/// Only with the `color` feature, which `facade` enables.
#[cfg(feature = "color")]
pub enum ColorChoice {
    Auto,
    Never,
}

/// Shadowed in `facade` by its own `parse`.
pub fn parse(name: &str) -> Command {
    Command::new(name)
}
