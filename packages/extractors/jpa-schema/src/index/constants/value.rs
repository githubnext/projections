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

/// An integer literal's value, `-` included: decimal, hexadecimal (`0x`),
/// binary (`0b`) or, in Java, octal (a leading `0`), with `_` between digits and
/// a `L` or `u` suffix. Java reads a hexadecimal, octal or binary literal as the
/// bits of a 32-bit `int`, or with `L` a 64-bit `long`, so `0xFFFFFFFF` is -1;
/// Kotlin reads one as its digits' value, so there it is 4294967295. `None` for a
/// floating-point literal, a misplaced `_` or one out of its type's range.
pub fn integer(literal: &str, kotlin: bool) -> Option<i64> {
    let (negative, literal) = match literal.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, literal),
    };
    let body = literal.trim_end_matches(['L', 'l', 'u', 'U']);
    let long = literal[body.len()..].contains(['L', 'l']);
    let prefixed = |lower: &str, upper: &str| body.strip_prefix(lower).or_else(|| body.strip_prefix(upper));
    let (radix, digits) = if let Some(hex) = prefixed("0x", "0X") {
        (16, hex)
    } else if let Some(binary) = prefixed("0b", "0B") {
        (2, binary)
    } else if !kotlin && body.len() > 1 && body.starts_with('0') {
        (8, body)
    } else {
        (10, body)
    };
    if digits.is_empty() || digits.starts_with(['_', '+']) || digits.ends_with('_') {
        return None;
    }
    let magnitude = u64::from_str_radix(&digits.replace('_', ""), radix).ok()?;
    if kotlin {
        let value = i64::try_from(magnitude).ok()?;
        return Some(if negative { -value } else { value });
    }
    if radix == 10 {
        // Java's largest literal, 2147483648 (or 9223372036854775808L), may only follow a `-`.
        let max = if long { i64::MAX as u64 } else { i32::MAX as u64 };
        if magnitude > max + u64::from(negative) {
            return None;
        }
        let value = i128::from(magnitude);
        return i64::try_from(if negative { -value } else { value }).ok();
    }
    Some(if long {
        let value = magnitude as i64;
        if negative { value.wrapping_neg() } else { value }
    } else {
        let value = u32::try_from(magnitude).ok()? as i32;
        i64::from(if negative { value.wrapping_neg() } else { value })
    })
}

#[cfg(test)]
mod tests {
    use super::integer;

    #[test]
    fn java_reads_hexadecimal_octal_and_binary_literals_as_twos_complement() {
        let java = |literal| integer(literal, false);
        assert_eq!(java("0xFFFFFFFF"), Some(-1));
        assert_eq!(java("0x8000_0000"), Some(i64::from(i32::MIN)));
        assert_eq!(java("0x7fffffff"), Some(i64::from(i32::MAX)));
        assert_eq!(java("0b1111_1111_1111_1111_1111_1111_1111_1110"), Some(-2));
        assert_eq!(java("037777777777"), Some(-1));
        assert_eq!(java("0_17"), Some(15));
        assert_eq!(java("-0xFFFFFFFF"), Some(1));
        assert_eq!(java("-0x80000000"), Some(i64::from(i32::MIN)));
        // A `long` is 64 bits wide.
        assert_eq!(java("0xFFFFFFFFL"), Some(4_294_967_295));
        assert_eq!(java("0xFFFF_FFFF_FFFF_FFFFL"), Some(-1));
        assert_eq!(java("0x8000000000000000L"), Some(i64::MIN));
        // An `int` literal past 32 bits, or a `long` past 64, doesn't compile.
        assert_eq!(java("0x1_0000_0000"), None);
        assert_eq!(java("040000000000"), None);
        assert_eq!(java("0x1_0000_0000_0000_0000L"), None);
        assert_eq!(java("09"), None);
    }

    #[test]
    fn java_decimal_literals_stay_in_their_types_range() {
        let java = |literal| integer(literal, false);
        assert_eq!(java("1_000"), Some(1000));
        assert_eq!(java("2147483647"), Some(2_147_483_647));
        assert_eq!(java("-2147483648"), Some(-2_147_483_648));
        assert_eq!(java("2147483648"), None);
        assert_eq!(java("-2147483649"), None);
        assert_eq!(java("2147483648L"), Some(2_147_483_648));
        assert_eq!(java("-9223372036854775808L"), Some(i64::MIN));
        assert_eq!(java("9223372036854775808L"), None);
        assert_eq!(java("0"), Some(0));
        assert_eq!(java("00"), Some(0));
    }

    #[test]
    fn underscores_go_only_between_digits() {
        for literal in ["1_", "1_L", "0x_F", "0xF_", "0b_1", "0x", "0x+1"] {
            assert_eq!(integer(literal, false), None, "{literal}");
            assert_eq!(integer(literal, true), None, "{literal}");
        }
        assert_eq!(integer("1__000", false), Some(1000));
    }

    #[test]
    fn kotlin_reads_a_literal_as_its_digits_value() {
        let kotlin = |literal| integer(literal, true);
        assert_eq!(kotlin("0xFFFFFFFF"), Some(4_294_967_295));
        assert_eq!(kotlin("0xFFFF_FFFFu"), Some(4_294_967_295));
        assert_eq!(kotlin("-0x7FFFFFFFFFFFFFFF"), Some(-i64::MAX));
        assert_eq!(kotlin("0xFFFFFFFFFFFFFFFF"), None);
        assert_eq!(kotlin("2147483648"), Some(2_147_483_648));
        // Kotlin has no octal literals.
        assert_eq!(kotlin("0"), Some(0));
        assert_eq!(kotlin("1.5"), None);
    }
}
