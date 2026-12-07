//! `projections enforce --record`: rewrites a rules file from a canonical,
//! fully covered verification, as text, so its comments and order stay. It
//! removes stale exceptions, moves entries whose IDs the extraction declares
//! renamed (keeping their reasons), lowers loose budgets to the violations
//! they cover, records the extractor and identity version the exceptions now
//! hold for, and with `add`, appends an exact entry with an empty reason for
//! each violation no entry matches.

use anyhow::{Context, Result, bail, ensure};
use projections_rules_yaml::{Document, Position, Style};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// What recording changed, for the command's report.
#[derive(Debug, Default)]
pub struct Recorded {
    pub text: String,
    pub removed: usize,
    pub moved: usize,
    pub lowered: usize,
    pub added: usize,
    /// Violations an entry matched but didn't accept, which need a person: `(rule, message, entry)`.
    pub undecided: Vec<(String, String, String)>,
}

enum Edit {
    /// Replace `length` characters at a 0-based line and character column.
    Replace {
        line: usize,
        column: usize,
        length: usize,
        text: String,
    },
    /// Delete lines `first..=last` (0-based).
    Delete { first: usize, last: usize },
    /// Insert lines after line `after` (0-based).
    Insert { after: usize, lines: Vec<String> },
}

impl Edit {
    fn line(&self) -> usize {
        match self {
            Edit::Replace { line, .. } => *line,
            Edit::Delete { first, .. } => *first,
            Edit::Insert { after, .. } => *after,
        }
    }
}

/// A scalar as YAML writes it: plain when that reads back as the same string, else single-quoted.
pub fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => {
            let plain = !text.is_empty()
                && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:@+".contains(c))
                && text
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '.' || c == '/')
                && !text.contains(": ")
                && !matches!(text.as_str(), "true" | "false" | "null" | "~")
                && text.parse::<f64>().is_err();
            if plain {
                text.clone()
            } else {
                format!("'{}'", text.replace('\'', "''"))
            }
        }
        Value::Array(items) => format!("[{}]", items.iter().map(scalar).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

fn parse(text: &str) -> Result<Document> {
    projections_rules_yaml::parse(text).map_err(|failure| {
        anyhow::anyhow!(
            failure
                .iter()
                .map(|diagnostic| diagnostic.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        )
    })
}

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

struct Writer<'a> {
    lines: Vec<&'a str>,
    document: &'a Document,
    edits: Vec<Edit>,
}

impl Writer<'_> {
    fn position(&self, pointer: &str) -> Result<Position> {
        self.document
            .positions
            .get(pointer)
            .copied()
            .with_context(|| format!("The rules file has no value at {pointer}"))
    }

    /// Replaces the plain or quoted scalar at `pointer` with `value`.
    fn replace(&mut self, pointer: &str, value: &Value) -> Result<()> {
        let position = self.position(pointer)?;
        let Style::Inline { quoted } = position.style else {
            bail!("The value at {pointer} is a block scalar; change it by hand");
        };
        let (line, column) = (position.line - 1, position.column - 1);
        let current = self.document.value.pointer(pointer).context("value")?;
        let written: String = match (current, quoted) {
            (Value::String(text), false) => text.clone(),
            (Value::String(_), true) => {
                let rest: String = self.lines[line].chars().skip(column).collect();
                let quote = rest.chars().next().context("quote")?;
                let close = rest[1..]
                    .char_indices()
                    .find(|(index, character)| {
                        *character == quote
                            && (quote != '\'' || !rest[1 + index + 1..].starts_with('\''))
                            && (quote != '"' || !rest[..1 + index].ends_with('\\'))
                    })
                    .map(|(index, _)| index)
                    .context("closing quote")?;
                rest[..close + 2].to_owned()
            }
            (other, _) => other.to_string(),
        };
        let rest: String = self.lines[line].chars().skip(column).collect();
        ensure!(
            rest.starts_with(&written),
            "The value at {pointer} isn't written as expected; change it by hand"
        );
        self.edits.push(Edit::Replace {
            line,
            column,
            length: written.chars().count(),
            text: scalar(value),
        });
        Ok(())
    }

    /// The first and last lines (0-based) of sequence item `pointer`, and its `- ` indentation.
    fn item(&self, pointer: &str) -> Result<(usize, usize, usize)> {
        let prefix = format!("{pointer}/");
        let first_value = self
            .document
            .positions
            .iter()
            .filter(|(path, _)| path.starts_with(&prefix))
            .map(|(_, position)| position.line - 1)
            .min()
            .with_context(|| format!("The rules file has no entry at {pointer}"))?;
        let start = (0..=first_value)
            .rev()
            .find(|&line| self.lines[line].trim_start().starts_with("- "))
            .with_context(|| format!("The entry at {pointer} isn't a block sequence item; change it by hand"))?;
        let indent = indentation(self.lines[start]);
        let mut end = start;
        for line in start + 1..self.lines.len() {
            let text = self.lines[line];
            let trimmed = text.trim_start();
            if trimmed.is_empty() || (trimmed.starts_with('#') && indentation(text) > indent) {
                continue;
            }
            if indentation(text) <= indent {
                break;
            }
            end = line;
        }
        Ok((start, end, indent))
    }

    fn delete_item(&mut self, pointer: &str) -> Result<()> {
        let (mut first, last, indent) = self.item(pointer)?;
        // Comments directly above an entry belong to it.
        while first > 0 && self.lines[first - 1].trim_start().starts_with('#') && indentation(self.lines[first - 1]) == indent {
            first -= 1;
        }
        self.edits.push(Edit::Delete { first, last });
        Ok(())
    }
}

/// Rewrites `text` (the rules file `verification` judged) as recording describes.
pub fn record(text: &str, verification: &Value, extractor: Option<(&str, &str)>, add: bool) -> Result<Recorded> {
    let document = parse(text)?;
    let mut writer = Writer {
        lines: text.split('\n').collect(),
        document: &document,
        edits: Vec::new(),
    };
    let mut recorded = Recorded::default();
    let results = verification["results"].as_array().context("results")?;
    for result in results {
        ensure!(
            result["coverage"] == "complete" && result["outcome"] != "error",
            "Rule {} can't be recorded: {}",
            result["rule"],
            result["error"].as_str().unwrap_or("its coverage is partial")
        );
    }
    for (index, result) in results.iter().enumerate() {
        let rule = format!("/rules/{index}");
        let moved: BTreeMap<&str, &serde_json::Map<String, Value>> = result["movedExceptions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| Some((entry["exception"].as_str()?, entry["renames"].as_object()?)))
            .collect();
        let stale: Vec<&str> = result["staleExceptions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let entries = document
            .value
            .pointer(&format!("{rule}/exceptions"))
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let removed: BTreeSet<&str> = stale.iter().copied().filter(|pointer| !moved.contains_key(pointer)).collect();
        for pointer in &stale {
            if let Some(renames) = moved.get(pointer) {
                {
                    recorded.moved += 1;
                    let keys = moved_keys(document.value.pointer(pointer).context("moved entry")?, renames);
                    for path in document.positions.keys() {
                        let Some(key) = path.strip_prefix(&format!("{pointer}/")) else {
                            continue;
                        };
                        let wanted = match key.strip_prefix("members/") {
                            Some(index) => index.parse::<usize>().ok().and_then(|index| keys.get("members")?.get(index)),
                            None if ["from", "to", "entity"].contains(&key) => keys.get(key),
                            None => None,
                        };
                        if let Some(wanted) = wanted
                            && document.value.pointer(path) != Some(wanted)
                        {
                            writer.replace(path, wanted)?;
                        }
                    }
                }
            }
        }
        recorded.removed += removed.len();
        let removing_all = entries > 0 && removed.len() == entries;
        if removing_all {
            // The whole `exceptions:` key goes, from its line through its last entry.
            let (first, _, _) = writer.item(&format!("{rule}/exceptions/0"))?;
            let (_, last, _) = writer.item(&format!("{rule}/exceptions/{}", entries - 1))?;
            let key = (0..first)
                .rev()
                .find(|&line| writer.lines[line].trim_start().starts_with("exceptions:"))
                .context("exceptions key")?;
            writer.edits.push(Edit::Delete { first: key, last });
        } else {
            for pointer in &removed {
                writer.delete_item(pointer)?;
            }
        }
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for violation in result["violations"].as_array().into_iter().flatten() {
            if let Some(pointer) = violation["exception"].as_str() {
                *counts.entry(pointer).or_default() += 1;
            }
        }
        for pointer in result["looseExceptions"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            writer.replace(
                &format!("{pointer}/max"),
                &Value::from(counts.get(pointer).copied().unwrap_or_default()),
            )?;
            recorded.lowered += 1;
        }
        let unmatched: Vec<&Value> = result["violations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|violation| violation.get("exception").is_none())
            .collect();
        for violation in &unmatched {
            if let Some(rejected) = violation.get("rejectedBy") {
                recorded.undecided.push((
                    result["rule"].as_str().unwrap_or_default().to_owned(),
                    violation["message"].as_str().unwrap_or_default().to_owned(),
                    format!(
                        "{} ({})",
                        rejected["exception"].as_str().unwrap_or_default(),
                        rejected["why"].as_str().unwrap_or_default()
                    ),
                ));
            }
        }
        if add && result["takesExceptions"] == true {
            let moved: Vec<(Map<String, Value>, bool)> = moved
                .iter()
                .filter_map(|(pointer, renames)| {
                    let entry = document.value.pointer(pointer)?;
                    Some((moved_keys(entry, renames), entry.get("max").is_some()))
                })
                .collect();
            let fresh: Vec<&&Value> = unmatched
                .iter()
                .filter(|violation| violation.get("rejectedBy").is_none() && !moved_covers(&moved, violation))
                .collect();
            if !fresh.is_empty() {
                recorded.added += fresh.len();
                append(&mut writer, &rule, entries, removing_all, &fresh)?;
            }
        }
    }
    if let Some((id, version)) = extractor {
        let wanted = serde_json::json!({"extractor": id, "version": version});
        match document.value.get("recorded-with") {
            Some(current) if *current == wanted => {}
            Some(_) => {
                writer.replace("/recorded-with/extractor", &wanted["extractor"])?;
                writer.replace("/recorded-with/version", &wanted["version"])?;
            }
            None => {
                let line = writer.position("/version")?.line - 1;
                writer.edits.push(Edit::Insert {
                    after: line,
                    lines: vec![format!(
                        "recorded-with: {{extractor: {}, version: {}}}",
                        scalar(&wanted["extractor"]),
                        format_args!("'{}'", version.replace('\'', "''"))
                    )],
                });
            }
        }
    }
    recorded.text = apply(&writer.lines, writer.edits);
    // What recording wrote reads back.
    parse(&recorded.text).context("The recorded rules file doesn't parse")?;
    Ok(recorded)
}

/// The keys an entry names its violations by.
const KEYS: [&str; 6] = ["from", "to", "entity", "field", "value", "members"];

/// A moved entry's keys once moved: each renamed ID replaced, and `members` sorted again, as the evaluator reads them.
fn moved_keys(entry: &Value, renames: &Map<String, Value>) -> Map<String, Value> {
    let rename = |id: &Value| id.as_str().and_then(|id| renames.get(id)).unwrap_or(id).clone();
    let mut keys = Map::new();
    for key in KEYS {
        let Some(value) = entry.get(key) else { continue };
        let value = match (key, value) {
            ("from" | "to" | "entity", _) => rename(value),
            ("members", Value::Array(members)) => {
                let mut members: Vec<Value> = members.iter().map(rename).collect();
                members.sort_by(|a, b| projections_engine::utf16_cmp(a.as_str().unwrap_or_default(), b.as_str().unwrap_or_default()));
                Value::Array(members)
            }
            _ => value.clone(),
        };
        keys.insert(key.to_owned(), value);
    }
    keys
}

/// Whether a moved entry, `(keys, has a budget)`, will match this violation once moved: on every key the entry
/// names, and for an exact entry, on every key the violation has.
fn moved_covers(moved: &[(Map<String, Value>, bool)], violation: &Value) -> bool {
    moved.iter().any(|(keys, budget)| {
        keys.iter().all(|(key, value)| violation.get(key) == Some(value))
            && (*budget || KEYS.iter().all(|key| violation.get(*key).is_none() || keys.contains_key(*key)))
    })
}

/// The YAML lines of an exact entry for a violation, with an empty reason.
fn entry(violation: &Value, indent: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for key in KEYS {
        let Some(value) = violation.get(key) else { continue };
        let marker = if lines.is_empty() { "- " } else { "  " };
        lines.push(format!("{}{marker}{key}: {}", " ".repeat(indent), scalar(value)));
    }
    lines.push(format!("{}  reason: ''", " ".repeat(indent)));
    lines
}

fn append(writer: &mut Writer, rule: &str, entries: usize, removing_all: bool, violations: &[&&Value]) -> Result<()> {
    if entries > 0 && !removing_all {
        let (_, last, indent) = writer.item(&format!("{rule}/exceptions/{}", entries - 1))?;
        let lines = violations.iter().flat_map(|violation| entry(violation, indent)).collect();
        writer.edits.push(Edit::Insert { after: last, lines });
        return Ok(());
    }
    // A new `exceptions:` key, after the rule's last line, at its keys' indentation.
    let (_, last, indent) = writer.item(rule)?;
    let keys = indent + 2;
    let mut lines = vec![format!("{}exceptions:", " ".repeat(keys))];
    lines.extend(violations.iter().flat_map(|violation| entry(violation, keys + 2)));
    writer.edits.push(Edit::Insert { after: last, lines });
    Ok(())
}

fn apply(lines: &[&str], mut edits: Vec<Edit>) -> String {
    let mut lines: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
    // Bottom up, and right to left within a line, so earlier positions stay valid. An insert after a line goes in
    // before an edit of that line: it lands below the line, so a delete of the line still removes only the line.
    edits.sort_by(|a, b| {
        b.line().cmp(&a.line()).then_with(|| match (a, b) {
            (Edit::Replace { column: x, .. }, Edit::Replace { column: y, .. }) => y.cmp(x),
            (Edit::Insert { .. }, _) => std::cmp::Ordering::Less,
            (_, Edit::Insert { .. }) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        })
    });
    for edit in edits {
        match edit {
            Edit::Replace {
                line,
                column,
                length,
                text,
            } => {
                let characters: Vec<char> = lines[line].chars().collect();
                let mut replaced: String = characters[..column].iter().collect();
                replaced.push_str(&text);
                replaced.extend(&characters[column + length..]);
                lines[line] = replaced;
            }
            Edit::Delete { first, last } => {
                lines.drain(first..=last);
            }
            Edit::Insert { after, lines: inserted } => {
                let at = (after + 1).min(lines.len());
                lines.splice(at..at, inserted);
            }
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
