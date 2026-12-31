//! Whole numbers in English, as the renderer kit formats them in `en`: `:integer`, with English's thousands
//! separators unless `useGrouping=never` (an exit code, or a byte count as a setting takes it), and `:kit:bytes`, a
//! byte count for people (`96 bytes`, `812 KiB`, `1.5 MiB`, `64 MiB`).

use super::Arg;

/// A kibibyte, in bytes.
const KIB: i64 = 1024;
/// A mebibyte, in bytes.
const MIB: i64 = KIB * KIB;
/// The least number `:kit:bytes` groups the digits of, as `Intl.NumberFormat`'s `useGrouping: 'min2'` does in `en`:
/// `1023 KiB`, but `10,240 MiB`.
const MIN2_GROUPED: u64 = 10_000;

/// The whole number `name` is.
fn whole(name: &str, value: &Arg) -> Result<i64, String> {
    match value {
        Arg::Integer(number) => Ok(*number),
        _ => Err(format!("the argument `{name}` isn't a whole number")),
    }
}

/// `number` with English's thousands separators (`1,234`), as `Intl.NumberFormat('en')` writes it.
fn grouped(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if number < 0 { format!("-{grouped}") } else { grouped }
}

/// `number` as `:kit:bytes` says it: grouped from five digits (`min2`).
fn min2(number: i64) -> String {
    if number.unsigned_abs() >= MIN2_GROUPED {
        grouped(number)
    } else {
        number.to_string()
    }
}

/// Whether `:integer`'s options group its digits: by default, and with `useGrouping` `auto` or `always`; not with
/// `never`.
fn grouping(options: &[(String, String)]) -> Result<bool, String> {
    let mut grouping = true;
    for (option, value) in options {
        match (option.as_str(), value.as_str()) {
            ("useGrouping", "auto" | "always") => grouping = true,
            ("useGrouping", "never") => grouping = false,
            (option, value) => return Err(format!("`:integer` takes no `{option}={value}`")),
        }
    }
    Ok(grouping)
}

/// `:integer`: a whole number, with English's thousands separators (`1,234`) unless `useGrouping=never` (`1234`).
pub(super) fn integer(name: &str, value: &Arg, options: &[(String, String)]) -> Result<String, String> {
    let grouping = grouping(options)?;
    let number = whole(name, value)?;
    if grouping { Ok(grouped(number)) } else { Ok(number.to_string()) }
}

/// `bytes` in tenths of a mebibyte, a half rounded to even, as Rust's `{:.1}` and `Intl.NumberFormat`'s
/// `roundingMode: 'halfEven'` round it (`1.25` is `1.2`).
fn tenths_of_mebibyte(bytes: i64) -> i64 {
    let (tenths, rest) = ((bytes / MIB) * 10 + (bytes % MIB) * 10 / MIB, (bytes % MIB) * 10 % MIB);
    let up = rest * 2 > MIB || (rest * 2 == MIB && tenths % 2 == 1);
    if up { tenths + 1 } else { tenths }
}

/// `:kit:bytes`: a byte count for people, as the renderer kit's `:kit:bytes` says it in `en`: whole mebibytes
/// (`64 MiB`), else mebibytes to one decimal (`1.5 MiB`, [`tenths_of_mebibyte`]), from one mebibyte; whole kibibytes,
/// rounded down (`812 KiB`), from one kibibyte; else bytes (`96 bytes`, and `1 bytes`, as the SDKs' messages say the
/// count beside it). Its digits are grouped only from five (`10,240 MiB`).
pub(super) fn bytes(name: &str, value: &Arg, options: &[(String, String)]) -> Result<String, String> {
    if let Some((option, value)) = options.first() {
        return Err(format!("`:kit:bytes` takes no `{option}={value}`"));
    }
    let bytes = whole(name, value)?;
    Ok(if bytes >= MIB && bytes % MIB == 0 {
        format!("{} MiB", min2(bytes / MIB))
    } else if bytes >= MIB {
        let tenths = tenths_of_mebibyte(bytes);
        format!("{}.{} MiB", min2(tenths / 10), tenths % 10)
    } else if bytes >= KIB {
        format!("{} KiB", min2(bytes / KIB))
    } else {
        format!("{} bytes", min2(bytes))
    })
}
