//! Calibration's view of the pre-tokenizer: reads JSON lines of `{"id", "text"}` on stdin and writes, for each, a
//! JSON line of its pieces, each `[text, [[table, length], …]]`. `tools/scripts/tokens/calibrate.py` runs it with
//! `--weights <table>`, the candidate table it is fitting (whose classes and common words decide the pieces; it needs no
//! costs yet), so the
//! weights are fitted to the pieces this crate makes.

use projections_tokens::Lexicon;
use std::io::{BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let path = match args.as_slice() {
        [_, flag, path] if flag == "--weights" => path,
        _ => return Err("usage: pieces --weights <table.json>".into()),
    };
    let lexicon = Lexicon::parse(&std::fs::read_to_string(path)?)?;
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let document: serde_json::Value = serde_json::from_str(&line?)?;
        let text = document["text"].as_str().ok_or("each line needs a text")?;
        let pieces: Vec<serde_json::Value> = projections_tokens::pieces::pieces(text, &lexicon)
            .iter()
            .map(|piece| {
                let terms: Vec<serde_json::Value> = piece
                    .terms
                    .as_slice()
                    .iter()
                    .map(|term| serde_json::json!([term.table.name(&lexicon.scripts), term.length]))
                    .collect();
                serde_json::json!([piece.text, terms])
            })
            .collect();
        writeln!(out, "{}", serde_json::json!({"id": document["id"], "pieces": pieces}))?;
    }
    Ok(())
}
