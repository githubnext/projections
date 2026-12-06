//! Constant values: Java and Kotlin literals, and `+` as the languages read it,
//! concatenating when either side is a string and adding integers otherwise.

/// What a constant expression holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Constant {
    Str(String),
    Int(i64),
    Bool(bool),
}

impl Constant {
    /// The value as string concatenation writes it.
    pub fn display(&self) -> String {
        match self {
            Constant::Str(text) => text.clone(),
            Constant::Int(value) => value.to_string(),
            Constant::Bool(value) => value.to_string(),
        }
    }

    /// `self + other`; `None` for a sum this reader doesn't evaluate.
    pub fn plus(self, other: Constant) -> Option<Constant> {
        match (self, other) {
            (Constant::Int(left), Constant::Int(right)) => left.checked_add(right).map(Constant::Int),
            (Constant::Str(left), right) => Some(Constant::Str(left + &right.display())),
            (left, Constant::Str(right)) => Some(Constant::Str(left.display() + &right)),
            _ => None,
        }
    }
}

/// An integer literal's value: decimal, hexadecimal (`0x`), binary (`0b`) or
/// Java octal (a leading `0`), with `_` separators and a `L` or `u` suffix.
/// `None` for a floating-point literal or one out of range.
pub fn integer(literal: &str) -> Option<i64> {
    let digits: String = literal.chars().filter(|c| *c != '_').collect();
    let (negative, digits) = match digits.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, digits.as_str()),
    };
    let body = digits.trim_end_matches(['L', 'l', 'u', 'U']);
    let prefixed = |lower: &str, upper: &str| body.strip_prefix(lower).or_else(|| body.strip_prefix(upper));
    let value = if let Some(hex) = prefixed("0x", "0X") {
        i64::from_str_radix(hex, 16).ok()
    } else if let Some(binary) = prefixed("0b", "0B") {
        i64::from_str_radix(binary, 2).ok()
    } else if body.len() > 1 && body.starts_with('0') {
        i64::from_str_radix(&body[1..], 8).ok()
    } else {
        body.parse().ok()
    }?;
    Some(if negative { -value } else { value })
}
