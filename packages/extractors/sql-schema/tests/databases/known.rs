//! The known divergences: where the model and a real database are known to disagree, each with why, in
//! `known-divergences.txt`. The list only shrinks: a divergence it doesn't list fails, and so does one it lists that no
//! longer diverges, so fixing one means removing its line.

use std::path::{Path, PathBuf};

/// The file, beside this module.
pub fn path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/databases/known-divergences.txt")
}

/// One listed divergence.
#[derive(Debug)]
pub struct Known {
    pub case: String,
    /// `postgresql`, `sqlite`, or an engine with a major version (`postgresql 16`) for one only it has.
    pub engine: String,
    pub path: String,
    pub reason: String,
    pub line: usize,
    /// The line as the file has it.
    pub text: String,
}

/// The separator between a line's fields.
pub const SEPARATOR: &str = " | ";

/// Every listed divergence; a line that isn't `case | engine | path | reason` fails the test.
pub fn load() -> Vec<Known> {
    let file = path();
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|(at, line)| {
            let fields: Vec<&str> = line.splitn(4, SEPARATOR).collect();
            let [case, engine, path, reason] = fields[..] else {
                panic!("{}:{}: not `case | engine | path | reason`: {line}", file.display(), at + 1);
            };
            assert!(
                !reason.trim().is_empty(),
                "{}:{}: a known divergence says why",
                file.display(),
                at + 1
            );
            Known {
                case: case.trim().to_owned(),
                engine: engine.trim().to_owned(),
                path: path.trim().to_owned(),
                reason: reason.trim().to_owned(),
                line: at + 1,
                text: line.to_owned(),
            }
        })
        .collect()
}

impl Known {
    /// Whether it's of the engine named `engine` at major version `version`.
    pub fn of(&self, engine: &str, version: u32) -> bool {
        self.engine == engine || self.engine == format!("{engine} {version}")
    }
}
