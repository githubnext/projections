//! Constant values: Java and Kotlin literals, and `+` as the languages read it,
//! concatenating when either side is a string and adding integers otherwise.

/// What a constant expression holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Constant {
    Str(String),
    /// An integer and its type, whose width `+` wraps at as the languages do.
    Int(i64, Width),
    Bool(bool),
}

/// An integer's type: Java's and Kotlin's `int` and `long`, and Kotlin's unsigned `UInt` and `ULong`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Int,
    Long,
    UInt,
    ULong,
}

impl Constant {
    /// The value as string concatenation writes it.
    pub fn display(&self) -> String {
        match self {
            Constant::Str(text) => text.clone(),
            Constant::Int(value, _) => value.to_string(),
            Constant::Bool(value) => value.to_string(),
        }
    }

    /// The value a field of the type named `ty` holds when initialized to `self`: an integer widened to `long` (or
    /// `ULong`) when the field is one, as assignment widens it; `None` for an integer a floating-point or character
    /// field holds, which string concatenation writes differently. A type this reader doesn't know as an integer's,
    /// such as a Kotlin `typealias` (which it doesn't resolve), widens it too, so a sum never wraps at 32 bits when
    /// the field might be a `Long`.
    pub fn declared(self, ty: Option<&str>) -> Option<Constant> {
        let Constant::Int(value, width) = self else {
            return Some(self);
        };
        let width = match (ty, width) {
            (Some("float" | "double" | "Float" | "Double" | "char" | "Char" | "Character"), _) => return None,
            (None | Some("int" | "Integer" | "Int" | "short" | "Short" | "byte" | "Byte"), _) => width,
            (Some("UInt" | "UShort" | "UByte"), _) => width,
            (_, Width::Int) => Width::Long,
            (_, Width::UInt) => Width::ULong,
            _ => width,
        };
        Some(Constant::Int(value, width))
    }

    /// `self + other`; `None` for a sum this reader doesn't evaluate.
    pub fn plus(self, other: Constant) -> Option<Constant> {
        match (self, other) {
            (Constant::Int(left, a), Constant::Int(right, b)) => sum(left, a, right, b),
            (Constant::Str(left), right) => Some(Constant::Str(left + &right.display())),
            (left, Constant::Str(right)) => Some(Constant::Str(left.display() + &right)),
            _ => None,
        }
    }
}

/// Two integers' sum in the wider of their types, wrapping at its width as Java and Kotlin do (`int` overflows to
/// negative). `None` for a signed and an unsigned integer, which Kotlin doesn't add, or a `ULong` past `i64`.
fn sum(left: i64, a: Width, right: i64, b: Width) -> Option<Constant> {
    use Width::*;
    let width = match (a, b) {
        _ if a == b => a,
        (Int, Long) | (Long, Int) => Long,
        (UInt, ULong) | (ULong, UInt) => ULong,
        _ => return None,
    };
    let value = match width {
        Int => i64::from((left as i32).wrapping_add(right as i32)),
        Long => left.wrapping_add(right),
        UInt => i64::from((left as u32).wrapping_add(right as u32)),
        ULong => i64::try_from((left as u64).wrapping_add(right as u64)).ok()?,
    };
    Some(Constant::Int(value, width))
}

/// An integer literal's value and type, `-` included: decimal, hexadecimal
/// (`0x`), binary (`0b`) or, in Java, octal (a leading `0`), with `_` between
/// digits and a `L` or `u` suffix. Java reads a hexadecimal, octal or binary
/// literal as the bits of a 32-bit `int`, or with `L` a 64-bit `long`, so
/// `0xFFFFFFFF` is -1; Kotlin reads one as its digits' value, an `Int` when it
/// fits and a `Long` otherwise, so there it is 4294967295. `None` for a
/// floating-point literal, a misplaced `_` or one out of its type's range.
pub fn integer(literal: &str, kotlin: bool) -> Option<Constant> {
    let (negative, literal) = match literal.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, literal),
    };
    let body = literal.trim_end_matches(['L', 'l', 'u', 'U']);
    let suffix = &literal[body.len()..];
    let long = suffix.contains(['L', 'l']);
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
    // Kotlin has no octal literals, and rejects a decimal one with a leading zero.
    let leading_zero = kotlin && radix == 10 && digits.len() > 1 && digits.starts_with('0');
    if leading_zero || digits.is_empty() || digits.starts_with(['_', '+']) || digits.ends_with('_') {
        return None;
    }
    let magnitude = u64::from_str_radix(&digits.replace('_', ""), radix).ok()?;
    if kotlin {
        if suffix.contains(['u', 'U']) {
            let unsigned = !long && u32::try_from(magnitude).is_ok();
            let width = if unsigned { Width::UInt } else { Width::ULong };
            return (!negative).then_some(Constant::Int(i64::try_from(magnitude).ok()?, width));
        }
        let value = i64::try_from(magnitude).ok()?;
        let value = if negative { -value } else { value };
        let width = if !long && i32::try_from(value).is_ok() {
            Width::Int
        } else {
            Width::Long
        };
        return Some(Constant::Int(value, width));
    }
    let width = if long { Width::Long } else { Width::Int };
    if radix == 10 {
        // Java's largest literal, 2147483648 (or 9223372036854775808L), may only follow a `-`.
        let max = if long { i64::MAX as u64 } else { i32::MAX as u64 };
        if magnitude > max + u64::from(negative) {
            return None;
        }
        let value = i128::from(magnitude);
        return Some(Constant::Int(i64::try_from(if negative { -value } else { value }).ok()?, width));
    }
    let value = if long {
        let value = magnitude as i64;
        if negative { value.wrapping_neg() } else { value }
    } else {
        let value = u32::try_from(magnitude).ok()? as i32;
        i64::from(if negative { value.wrapping_neg() } else { value })
    };
    Some(Constant::Int(value, width))
}

#[cfg(test)]
mod tests {
    use super::{Constant, Width, integer};

    fn value(literal: &str, kotlin: bool) -> Option<i64> {
        match integer(literal, kotlin)? {
            Constant::Int(value, _) => Some(value),
            _ => None,
        }
    }

    #[test]
    fn java_reads_hexadecimal_octal_and_binary_literals_as_twos_complement() {
        let java = |literal| value(literal, false);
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
        let java = |literal| value(literal, false);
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
            assert_eq!(value(literal, false), None, "{literal}");
            assert_eq!(value(literal, true), None, "{literal}");
        }
        assert_eq!(value("1__000", false), Some(1000));
    }

    #[test]
    fn kotlin_reads_a_literal_as_its_digits_value() {
        let kotlin = |literal| value(literal, true);
        assert_eq!(kotlin("0xFFFFFFFF"), Some(4_294_967_295));
        assert_eq!(kotlin("0xFFFF_FFFFu"), Some(4_294_967_295));
        assert_eq!(kotlin("-0x7FFFFFFFFFFFFFFF"), Some(-i64::MAX));
        assert_eq!(kotlin("0xFFFFFFFFFFFFFFFF"), None);
        assert_eq!(kotlin("2147483648"), Some(2_147_483_648));
        // Kotlin has no octal literals, and no decimal ones with a leading zero.
        assert_eq!(kotlin("0"), Some(0));
        assert_eq!(kotlin("010"), None);
        assert_eq!(kotlin("09"), None);
        assert_eq!(kotlin("1.5"), None);
    }

    #[test]
    fn sums_wrap_at_the_width_of_the_wider_type() {
        let java = |literal| integer(literal, false).unwrap();
        let plus = |left, right| java(left).plus(java(right));
        assert_eq!(plus("0x80000000", "-1"), Some(Constant::Int(i64::from(i32::MAX), Width::Int)));
        assert_eq!(plus("2147483647", "1"), Some(Constant::Int(i64::from(i32::MIN), Width::Int)));
        assert_eq!(plus("2147483647", "1L"), Some(Constant::Int(2_147_483_648, Width::Long)));
        assert_eq!(plus("9223372036854775807L", "1"), Some(Constant::Int(i64::MIN, Width::Long)));
        let kotlin = |literal| integer(literal, true).unwrap();
        assert_eq!(kotlin("0xFFFFFFFF"), Constant::Int(4_294_967_295, Width::Long));
        assert_eq!(kotlin("0xFFFFFFFFu").plus(kotlin("1u")), Some(Constant::Int(0, Width::UInt)));
        assert_eq!(kotlin("1u").plus(kotlin("1")), None);
        assert_eq!(integer("-1u", true), None);
    }

    #[test]
    fn a_field_widens_the_integer_it_is_initialized_to() {
        let int = |value| Constant::Int(value, Width::Int);
        let wide = int(i64::from(i32::MAX)).declared(Some("long")).unwrap();
        assert_eq!(wide.plus(int(1)), Some(Constant::Int(2_147_483_648, Width::Long)));
        assert_eq!(int(1).declared(Some("Long")), Some(Constant::Int(1, Width::Long)));
        assert_eq!(
            Constant::Int(1, Width::UInt).declared(Some("ULong")),
            Some(Constant::Int(1, Width::ULong))
        );
        assert_eq!(int(1).declared(Some("int")), Some(int(1)));
        assert_eq!(int(1).declared(None), Some(int(1)));
        // A Kotlin property's inferred type never narrows a literal past `Int`.
        let long = Constant::Int(4_294_967_295, Width::Long);
        assert_eq!(long.clone().declared(Some("Int")), Some(long));
        assert_eq!(int(1).declared(Some("double")), None);
        // A type it doesn't know, such as a `typealias WideId = Long`, might be a `Long`.
        assert_eq!(int(1).declared(Some("WideId")), Some(Constant::Int(1, Width::Long)));
        assert_eq!(int(1).declared(Some("Short")), Some(int(1)));
        let text = Constant::Str("a".into());
        assert_eq!(text.clone().declared(Some("String")), Some(text));
    }
}
