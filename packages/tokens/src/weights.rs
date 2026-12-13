//! A version's weight table, `weights/<version>.json`: how the pre-tokenizer
//! classifies characters and which words it knows, and what each class of piece
//! costs per tokenizer family, fitted by `tools/scripts/tokens/calibrate.py`
//! against real tokenizers. Costs are integer milli-tokens and ranges are per
//! mille, so every port of the estimator does the same integer arithmetic.

use crate::classes::{CharClass, ClassRange, Script};
use crate::pieces::Table;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

/// What a piece of one table costs by its length.
#[derive(Clone, Debug, PartialEq)]
pub struct Costs {
    /// The cost of lengths 1, 2, … in milli-tokens.
    pub lengths: Vec<u64>,
    /// What each character past the last of `lengths` adds.
    pub beyond: u64,
}

impl Costs {
    /// The cost of a piece of `length`: nothing when empty, its entry in `lengths`, or the last entry plus
    /// `beyond` for each character past it.
    pub fn cost(&self, length: usize) -> u64 {
        let Some(last) = self.lengths.len().checked_sub(1) else {
            return self.beyond * length as u64;
        };
        match length {
            0 => 0,
            n if n <= self.lengths.len() => self.lengths[n - 1],
            n => self.lengths[last] + self.beyond * (n - self.lengths.len()) as u64,
        }
    }
}

/// How far a family's real counts may sit from its estimates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bounds {
    /// Measured: the lowest and highest count to expect, per mille of the estimate.
    Range { low: u64, high: u64 },
    /// From the lowest to the highest end of these families' ranges (each of which has a `Range`).
    Spans(Vec<String>),
}

/// One tokenizer family's column: its costs and how far a count may sit from its estimate.
#[derive(Clone, Debug)]
pub struct Family {
    pub name: String,
    pub description: String,
    pub bounds: Bounds,
    costs: Vec<Costs>,
}

impl Family {
    /// The costs of one table.
    pub fn costs(&self, table: Table) -> &Costs {
        &self.costs[table.index()]
    }
}

/// What the pre-tokenizer reads from the table: how to classify characters and which words are common.
#[derive(Clone, Debug)]
pub struct Lexicon {
    /// The scripts whose letters have tables of their own, by name; one is `other`, for letters no range names.
    pub scripts: Vec<String>,
    pub other: Script,
    pub ranges: Vec<ClassRange>,
    /// Words that are one token in every measured tokenizer, written as they appear without a leading space.
    pub common: HashSet<String>,
}

/// The pre-tokenizers, by the number a table names in `pretokenizer`. A pre-tokenizer never changes either: a new way
/// of splitting text is a new number, beside the old.
pub const PRETOKENIZERS: &[u64] = &[1];

/// A version's whole table.
#[derive(Clone, Debug)]
pub struct Weights {
    /// The estimator's version, which an extraction records beside an estimate.
    pub estimator: String,
    /// The pre-tokenizer it splits text with.
    pub pretokenizer: u64,
    /// The family an estimate uses when none is named.
    pub default_family: String,
    pub lexicon: Lexicon,
    pub families: BTreeMap<String, Family>,
    /// The families' names, in alphabetical order (which every port can reproduce, whatever its maps keep).
    pub order: Vec<String>,
}

impl Weights {
    /// Reads a weight table; a malformed one is an error naming what is wrong.
    pub fn parse(text: &str) -> Result<Weights, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| format!("{e}"))?;
        let estimator = string(&value, "estimator")?;
        let default_family = string(&value, "default")?;
        let (pretokenizer, lexicon) = Lexicon::read(&value)?;
        let columns = value["families"].as_object().ok_or("`families` must be an object")?;
        let mut families = BTreeMap::new();
        for (name, column) in columns {
            families.insert(name.clone(), family(name, column, &lexicon.scripts)?);
        }
        let order = families.keys().cloned().collect();
        if !families.contains_key(&default_family) {
            return Err(format!("the default family {default_family:?} has no column"));
        }
        for family in families.values() {
            if let Bounds::Spans(spanned) = &family.bounds {
                let measured = |name: &String| {
                    matches!(
                        families.get(name),
                        Some(Family {
                            bounds: Bounds::Range { .. },
                            ..
                        })
                    )
                };
                if spanned.is_empty() || !spanned.iter().all(measured) {
                    return Err(format!("{} spans families without a range", family.name));
                }
            }
        }
        Ok(Weights {
            estimator,
            pretokenizer,
            default_family,
            lexicon,
            families,
            order,
        })
    }
}

impl Lexicon {
    /// Reads the pre-tokenizer's part of a table, `pretokenizer`, `classes` and `common`, alone: calibration splits
    /// text with a candidate table before it has any costs.
    pub fn parse(text: &str) -> Result<Lexicon, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| format!("{e}"))?;
        Ok(Lexicon::read(&value)?.1)
    }

    fn read(value: &Value) -> Result<(u64, Lexicon), String> {
        let pretokenizer = count(&value["pretokenizer"], "pretokenizer")?;
        if !PRETOKENIZERS.contains(&pretokenizer) {
            return Err(format!("pre-tokenizer {pretokenizer} doesn't exist"));
        }
        let ranges = value["classes"].as_array().ok_or("`classes` must be an array")?;
        let scripts = value["scripts"].as_array().ok_or("`scripts` must be an array")?;
        let scripts: Vec<String> = scripts
            .iter()
            .map(|name| name.as_str().filter(|n| !n.is_empty()).map(str::to_owned))
            .collect::<Option<_>>()
            .ok_or("each script is a name")?;
        let other = scripts.iter().position(|s| s == "other").ok_or("`scripts` must include `other`")?;
        if scripts.len() > usize::from(u8::MAX) {
            return Err("too many scripts".into());
        }
        let ranges = ranges
            .iter()
            .map(|range| class_range(range, &scripts))
            .collect::<Result<Vec<_>, _>>()?;
        if ranges.windows(2).any(|pair| pair[0].last >= pair[1].first) {
            return Err("`classes` must be sorted and disjoint".into());
        }
        let common = value["common"].as_str().ok_or("`common` must be a string of words")?;
        let common: HashSet<String> = common.split(' ').filter(|w| !w.is_empty()).map(str::to_owned).collect();
        if !common.iter().all(|word| is_word(word)) {
            return Err("each `common` word is ASCII letters".into());
        }
        Ok((
            pretokenizer,
            Lexicon {
                scripts,
                other: Script(other as u8),
                ranges,
                common,
            },
        ))
    }
}

/// Whether a common word is one the pre-tokenizer can make: ASCII letters, uppercase ones only before lowercase ones.
fn is_word(word: &str) -> bool {
    let lowers = word.trim_start_matches(|c: char| c.is_ascii_uppercase());
    !word.is_empty() && lowers.chars().all(|c| c.is_ascii_lowercase())
}

fn string(value: &Value, key: &str) -> Result<String, String> {
    value[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("`{key}` must be a string"))
}

fn count(value: &Value, what: &str) -> Result<u64, String> {
    value.as_u64().ok_or_else(|| format!("{what} must be a nonnegative integer"))
}

/// `["0080", "009F", "punct"]`: an inclusive range of code points in hexadecimal and its class.
fn class_range(value: &Value, scripts: &[String]) -> Result<ClassRange, String> {
    let parts = value.as_array().filter(|parts| parts.len() == 3);
    let parts = parts.ok_or("each class range is [first, last, class]")?;
    let code = |part: &Value| {
        part.as_str()
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .ok_or(format!("{part} is not a hexadecimal code point"))
    };
    let (first, last) = (code(&parts[0])?, code(&parts[1])?);
    let class = parts[2].as_str().and_then(|name| CharClass::from_name(name, scripts));
    let class = class.ok_or(format!("{} is not a class", parts[2]))?;
    if first < 0x80 || last < first {
        return Err(format!("[{first:X}, {last:X}] is not a range of non-ASCII code points"));
    }
    Ok(ClassRange { first, last, class })
}

/// Every table a family has: the fixed ones, then one per script.
pub fn tables_of(scripts: &[String]) -> Vec<Table> {
    let per_script = (0..scripts.len()).map(|index| Table::Script(Script(index as u8)));
    Table::FIXED.iter().copied().chain(per_script).collect()
}

fn family(name: &str, value: &Value, scripts: &[String]) -> Result<Family, String> {
    let description = string(value, "description")?;
    let bounds = match value["spans"].as_array() {
        Some(spanned) => Bounds::Spans(
            spanned
                .iter()
                .map(|name| name.as_str().map(str::to_owned).ok_or(format!("{name}.spans holds names")))
                .collect::<Result<_, _>>()?,
        ),
        None => Bounds::Range {
            low: count(&value["range"]["low"], "range.low")?,
            high: count(&value["range"]["high"], "range.high")?,
        },
    };
    let tables = &value["tables"];
    let costs = tables_of(scripts)
        .iter()
        .map(|table| {
            let costs = &tables[table.name(scripts)];
            let lengths = costs["lengths"]
                .as_array()
                .ok_or(format!("{name}.{} has no lengths", table.name(scripts)))?;
            let lengths = lengths.iter().map(|cost| count(cost, "a cost")).collect::<Result<Vec<_>, _>>()?;
            Ok(Costs {
                lengths,
                beyond: count(&costs["beyond"], "beyond")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Family {
        name: name.to_owned(),
        description,
        bounds,
        costs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_piece_costs_the_last_length_and_more_per_character() {
        let costs = Costs {
            lengths: vec![1000, 1500],
            beyond: 400,
        };
        assert_eq!([costs.cost(0), costs.cost(1), costs.cost(2), costs.cost(5)], [0, 1000, 1500, 2700]);
    }

    #[test]
    fn the_shipped_table_has_every_table_for_every_family() {
        let weights = Weights::parse(crate::VERSIONS[0].1).expect("valid");
        assert!(weights.families.contains_key(&weights.default_family));
        for family in weights.families.values() {
            for table in tables_of(&weights.lexicon.scripts) {
                let name = table.name(&weights.lexicon.scripts);
                assert!(!family.costs(table).lengths.is_empty(), "{}.{name}", family.name);
            }
        }
    }

    #[test]
    fn class_ranges_must_be_sorted_and_disjoint() {
        let text = crate::VERSIONS[0]
            .1
            .replacen("[\"0080\", \"009F\", \"punct\"]", "[\"0080\", \"00A5\", \"punct\"]", 1);
        assert_eq!(Weights::parse(&text).unwrap_err(), "`classes` must be sorted and disjoint");
    }
}
