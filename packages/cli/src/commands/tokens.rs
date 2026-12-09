//! `projections tokens`: how many tokens a model counts in a text, estimated
//! with the token estimator (`projections-tokens`), for checking a prompt by
//! hand. Definitions and rules name their estimator version; here the newest is
//! the default, and the output names the version used.

use anyhow::{Context, Result, ensure};
use clap::Args;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::artifact::{self, MAX_DOCUMENT_BYTES};
use crate::help_text;

/// Digits between thousands separators in the text output.
const DIGIT_GROUP: usize = 3;

#[derive(Args)]
#[command(after_help = help_text::from_markdown(include_str!("help/tokens.after-help.md")))]
pub struct Tokens {
    /// The text's file, or - for standard input
    #[arg(default_value = "-")]
    pub file: PathBuf,
    /// The token estimator version [default: the newest]
    #[arg(long, value_name = "VERSION")]
    pub estimator: Option<String>,
    /// The tokenizer family: typical, o200k, cl100k, claude or gemini [default: the version's, typical]
    #[arg(long, value_name = "FAMILY", conflicts_with = "all")]
    pub family: Option<String>,
    /// Estimate for every family
    #[arg(long)]
    pub all: bool,
    /// Print the estimates as JSON
    #[arg(long)]
    pub json: bool,
}

pub fn tokens(directory: &Path, args: Tokens) -> Result<()> {
    let text = read(directory, &args.file)?;
    let version = args.estimator.as_deref().unwrap_or_else(|| projections_tokens::latest());
    let weights = projections_tokens::estimator(version)?;
    let families: Vec<Option<&str>> = match args.all {
        true => weights.order.iter().map(|family| Some(family.as_str())).collect(),
        false => vec![args.family.as_deref()],
    };
    let estimates = families
        .into_iter()
        .map(|family| weights.estimate(&text, family))
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = io::stdout().lock();
    if args.json {
        let documents: Vec<Value> = estimates.iter().map(document).collect();
        let value = if args.all { json!(documents) } else { documents[0].clone() };
        writeln!(out, "{}", serde_json::to_string_pretty(&value)?)?;
    } else {
        for estimate in &estimates {
            writeln!(out, "{}", line(estimate))?;
        }
    }
    Ok(())
}

/// The text: the file's, relative to the directory the command runs in (`-C`), or standard input's for `-`.
fn read(directory: &Path, file: &Path) -> Result<String> {
    let bytes = if file.as_os_str() == "-" {
        let mut bytes = Vec::new();
        io::stdin().take(MAX_DOCUMENT_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= MAX_DOCUMENT_BYTES,
            "Standard input exceeds {} MiB",
            MAX_DOCUMENT_BYTES / (1024 * 1024)
        );
        bytes
    } else {
        artifact::read_artifact(&directory.join(file), MAX_DOCUMENT_BYTES)?
    };
    String::from_utf8(bytes).context("The text must be UTF-8")
}

fn document(estimate: &projections_tokens::Estimate) -> Value {
    json!({
        "estimate": estimate.estimate,
        "low": estimate.low,
        "high": estimate.high,
        "estimator": estimate.estimator,
        "family": estimate.family,
    })
}

/// `1,234 tokens (1,130–1,360), typical, estimator 1`.
fn line(estimate: &projections_tokens::Estimate) -> String {
    format!(
        "{} tokens ({}–{}), {}, estimator {}",
        grouped(estimate.estimate),
        grouped(estimate.low),
        grouped(estimate.high),
        estimate.family,
        estimate.estimator
    )
}

/// A number with its digits in groups of three: `25000` reads `25,000`.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / DIGIT_GROUP);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(DIGIT_GROUP) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_names_the_family_and_version_and_groups_digits() {
        let estimate = projections_tokens::estimate(&"word ".repeat(3000), "1", Some("o200k")).unwrap();
        let line = line(&estimate);
        assert!(line.ends_with(", o200k, estimator 1"), "{line}");
        assert!(line.starts_with(&format!("{} tokens (", grouped(estimate.estimate))), "{line}");
        assert_eq!(
            [grouped(0), grouped(999), grouped(1000), grouped(1_234_567)],
            ["0", "999", "1,000", "1,234,567"]
        );
    }
}
