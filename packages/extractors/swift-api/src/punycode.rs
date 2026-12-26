//! Swift's Punycode, which mangles an identifier with characters outside ASCII (`Café` as `Caf_dma`): RFC 3492 with
//! `_` as the delimiter and digits `a` to `z` then `A` to `J`, as Swift's demangler decodes it.

/// The digits' base.
const BASE: u32 = 36;
/// The least threshold of a digit.
const T_MIN: u32 = 1;
/// The greatest threshold of a digit.
const T_MAX: u32 = 26;
/// The bias adaptation's skew.
const SKEW: u32 = 38;
/// The first bias adaptation's damping.
const DAMP: u32 = 700;
/// The bias before the first adaptation.
const INITIAL_BIAS: u32 = 72;
/// The first code point outside the basic ones.
const INITIAL_N: u32 = 128;
/// Where Swift maps an ASCII character that can't be in a symbol, which it encodes as one outside ASCII.
const NON_SYMBOL_BASE: u32 = 0xD800;
/// How many code points from [`NON_SYMBOL_BASE`] stand for ASCII characters.
const NON_SYMBOL_RANGE: u32 = 0x80;

/// A digit's value: `a` to `z` are 0 to 25, `A` to `J` 26 to 35.
fn digit(byte: u8) -> Option<u32> {
    match byte {
        b'a'..=b'z' => Some(u32::from(byte - b'a')),
        b'A'..=b'J' => Some(u32::from(byte - b'A') + 26),
        _ => None,
    }
}

/// The bias after a delta.
fn adapt(delta: u32, points: u32, first: bool) -> u32 {
    let mut delta = if first { delta / DAMP } else { delta / 2 };
    delta += delta / points;
    let mut k = 0;
    while delta > ((BASE - T_MIN) * T_MAX) / 2 {
        delta /= BASE - T_MIN;
        k += BASE;
    }
    k + ((BASE - T_MIN + 1) * delta) / (delta + SKEW)
}

/// The identifier `encoded` mangles; `None` when it isn't valid Punycode.
pub(crate) fn decode(encoded: &str) -> Option<String> {
    let (basic, mut rest) = match encoded.rfind('_') {
        Some(at) => (&encoded[..at], &encoded.as_bytes()[at + 1..]),
        None => ("", encoded.as_bytes()),
    };
    if !basic.is_ascii() {
        return None;
    }
    let mut points: Vec<u32> = basic.bytes().map(u32::from).collect();
    let (mut n, mut i, mut bias) = (INITIAL_N, 0_u32, INITIAL_BIAS);
    while !rest.is_empty() {
        let (old, mut weight) = (i, 1_u32);
        let mut k = BASE;
        loop {
            let (&byte, after) = rest.split_first()?;
            rest = after;
            let value = digit(byte)?;
            i = i.checked_add(value.checked_mul(weight)?)?;
            let threshold = k.saturating_sub(bias).clamp(T_MIN, T_MAX);
            if value < threshold {
                break;
            }
            weight = weight.checked_mul(BASE - threshold)?;
            k += BASE;
        }
        let count = u32::try_from(points.len()).ok()? + 1;
        bias = adapt(i - old, count, old == 0);
        n = n.checked_add(i / count)?;
        i %= count;
        if n < INITIAL_N {
            return None;
        }
        points.insert(usize::try_from(i).ok()?, n);
        i += 1;
    }
    points
        .into_iter()
        .map(|point| {
            let point = if (NON_SYMBOL_BASE..NON_SYMBOL_BASE + NON_SYMBOL_RANGE).contains(&point) {
                point - NON_SYMBOL_BASE
            } else {
                point
            };
            char::from_u32(point)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn decodes_swifts_punycode() {
        assert_eq!(decode("Caf_dma").as_deref(), Some("Café"));
        assert_eq!(decode("Caf_d!a"), None);
    }
}
