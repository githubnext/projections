//! Rewrites the answers in `packages/schemas/fixtures/token-estimates.json` with `--write`, or prints them, or lists
//! the versions the crate ships with `--versions`. `tools/scripts/tokens/calibrate.py` runs it for a new version.

#[path = "../tests/common/mod.rs"]
mod common;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|arg| arg == "--versions") {
        println!("{}", projections_tokens::versions().collect::<Vec<_>>().join(" "));
        return Ok(());
    }
    let path = common::fixture_path();
    let fixture: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let text = common::render(&common::answered_fixture(&fixture));
    if std::env::args().any(|arg| arg == "--write") {
        std::fs::write(&path, text)?;
    } else {
        print!("{text}");
    }
    Ok(())
}
