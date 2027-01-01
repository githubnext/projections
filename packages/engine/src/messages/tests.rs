use super::{Arg, Catalog, Message};

const ID: &str = "a.b";

fn catalog(source: &str) -> Result<Catalog, String> {
    Catalog::new([(ID.to_owned(), source.to_owned())])
}

fn english(source: &str, message: Message) -> String {
    catalog(source).unwrap().format(&message).unwrap()
}

/// Why a catalog with `source` is refused, without the message's ID.
fn refused(source: &str) -> String {
    let error = catalog(source).unwrap_err();
    error.strip_prefix("The message `a.b` doesn't parse: ").unwrap_or(&error).to_owned()
}

/// Why formatting `message` with `source` fails, without the message's ID.
fn failure(source: &str, message: Message) -> String {
    let error = catalog(source).unwrap().format(&message).unwrap_err();
    error.strip_prefix("The message `a.b`: ").unwrap_or(&error).to_owned()
}

fn message() -> Message {
    Message::new(ID)
}

#[test]
fn text_arguments_and_code_markup_read_as_english() {
    let said = message().arg("name", "we`b\\").arg("rule", "r");
    assert_eq!(
        english("{#code}{$name}{/code} is {$name :string} ({$rule}).", said),
        "`we\\`b\\\\` is we`b\\ (r)."
    );
    assert_eq!(english("\\{x\\} \\| \\\\", message()), "{x} | \\");
    // Whitespace around an expression, and before its end, is no part of it.
    assert_eq!(english("{ $x }{\t$x :string }", message().arg("x", "x")), "xx");
    // Names have letters, digits, `_`, `-` and `.` after their first letter.
    assert_eq!(
        english("{$a_1-b.c} {$naïve}", message().arg("a_1-b.c", "x").arg("naïve", "y")),
        "x y"
    );
    assert_eq!(
        english("{$x :kit:list serial=false }", message().arg("x", vec!["a", "b", "c"])),
        "a, b and c"
    );
}

#[test]
fn integers_have_english_thousands_separators() {
    for (count, said) in [(0, "0"), (999, "999"), (1000, "1,000"), (1_234_567, "1,234,567"), (-1000, "-1,000")] {
        assert_eq!(english("{$n :integer}", message().arg("n", count as i64)), said);
    }
    assert_eq!(english("{$n :integer}", message().arg("n", 12_345_usize)), "12,345");
    assert_eq!(Arg::from(usize::MAX), Arg::Integer(i64::MAX));
}

#[test]
fn integers_without_grouping_are_said_as_written() {
    let say = |source: &str, number: i64| english(source, message().arg("n", number));
    assert_eq!(say("{$n :integer useGrouping=never}", 3_221_226_505), "3221226505");
    assert_eq!(say("{$n :integer useGrouping=never}", -1000), "-1000");
    assert_eq!(say("{$n :integer useGrouping=auto}", 1000), "1,000");
    assert_eq!(say("{$n :integer useGrouping=always}", 1000), "1,000");
    assert_eq!(say(".input {$n :integer useGrouping=never}\n{{{$n}}}", 1000), "1000");
}

#[test]
fn byte_counts_are_said_in_bytes_kibibytes_or_mebibytes() {
    for (bytes, said) in [
        (0_i64, "0 bytes"),
        (1, "1 bytes"),
        (11, "11 bytes"),
        (1023, "1023 bytes"),
        (1024, "1 KiB"),
        (3000, "2 KiB"),
        (1_048_575, "1023 KiB"),
        (1_048_576, "1 MiB"),
        (1_048_577, "1.0 MiB"),
        (1_310_720, "1.3 MiB"),
        (1_310_719, "1.2 MiB"),
        (3_407_872, "3.3 MiB"),
        (3_407_871, "3.2 MiB"),
        (4_141_875, "3.9 MiB"),
        (4_141_876, "4.0 MiB"),
        (1_310_721, "1.3 MiB"),
        (1_572_864, "1.5 MiB"),
        (2_097_151, "2.0 MiB"),
        (134_217_728, "128 MiB"),
        (1024 * 1_048_576, "1024 MiB"),
        (10_240 * 1_048_576, "10,240 MiB"),
    ] {
        assert_eq!(english("{$n :kit:bytes}", message().arg("n", bytes)), said, "{bytes}");
    }
}

#[test]
fn lists_join_as_english_does() {
    let say = |options: &str, items: &[&str]| english(&format!("{{$items :kit:list{options}}}"), message().arg("items", items.to_vec()));
    assert_eq!(say("", &[]), "");
    assert_eq!(say("", &["a"]), "a");
    assert_eq!(say("", &["a", "b"]), "a and b");
    assert_eq!(say("", &["a", "b", "c"]), "a, b, and c");
    assert_eq!(say(" type=conjunction serial=true", &["a", "b", "c"]), "a, b, and c");
    assert_eq!(say(" serial=false", &["a", "b", "c"]), "a, b and c");
    assert_eq!(say(" type=disjunction", &["a", "b"]), "a or b");
    assert_eq!(say(" type=disjunction serial=false", &["a", "b", "c"]), "a, b or c");
    assert_eq!(say(" item=code serial=false", &["a", "b", "c"]), "`a`, `b` and `c`");
    assert_eq!(say(" item=code separator=| → |", &["a", "b", "c"]), "`a` → `b` → `c`");
    assert_eq!(say(" separator=|\\|\\\\|", &["a", "b"]), "a|\\b");
    let owned = message().arg("items", vec!["x".to_owned()]).arg("name", String::from("y"));
    assert_eq!(english("{$items :kit:list} {$name}", owned), "x y");
}

#[test]
fn match_prefers_an_exact_key_in_selector_order_then_star() {
    let source = ".input {$a :string}\n.input {$b :string}\n.match $a $b\nx y {{xy}}\nx * {{x*}}\n* y {{*y}}\n* * {{**}}";
    let say = |a: &str, b: &str| english(source, message().arg("a", a).arg("b", b));
    assert_eq!(say("x", "y"), "xy");
    assert_eq!(say("x", "z"), "x*");
    assert_eq!(say("w", "y"), "*y");
    assert_eq!(say("w", "z"), "**");
    let quoted = ".input {$kind :string}\n.match $kind\n|dev deps| {{{$kind} in development}}\n|a\\|b| {{bar}}\ndev-deps2.x {{named}}\n* {{{$kind}}}";
    assert_eq!(english(quoted, message().arg("kind", "dev deps")), "dev deps in development");
    assert_eq!(english(quoted, message().arg("kind", "a|b")), "bar");
    assert_eq!(english(quoted, message().arg("kind", "dev-deps2.x")), "named");
    assert_eq!(english(quoted, message().arg("kind", "other")), "other");
    assert_eq!(english("{{quoted {$x}}}", message().arg("x", "x")), "quoted x");
    assert_eq!(
        english("  .input {$x :string}\n{{declared {$x}}}  ", message().arg("x", "x")),
        "declared x"
    );
}

#[test]
fn a_count_selects_an_exact_number_then_its_english_plural_category() {
    let source = ".input {$n :integer useGrouping=never}\n.input {$more :integer}\n.match $n $more\n0 * {{none}}\none 0 {{{$n} path}}\n* 0 {{{$n} paths}}\n* * {{{$n} paths and {$more} more}}";
    for (count, more, said) in [
        (0_i64, 0_i64, "none"),
        (1, 0, "1 path"),
        (2, 0, "2 paths"),
        (12_345, 0, "12345 paths"),
        (11, 1, "11 paths and 1 more"),
    ] {
        assert_eq!(english(source, message().arg("n", count).arg("more", more)), said, "{count} {more}");
    }
    let categories = ".input {$n :integer}\n.match $n\none {{one}}\nother {{other}}\n* {{any}}";
    assert_eq!(english(categories, message().arg("n", 1_i64)), "one");
    assert_eq!(english(categories, message().arg("n", 21_i64)), "other");
    // As `Intl.PluralRules` says it: -1 is `one` too.
    assert_eq!(english(categories, message().arg("n", -1_i64)), "one");
    assert_eq!(english(categories, message().arg("n", -2_i64)), "other");
}

#[test]
fn an_expression_without_a_function_takes_its_variables_declaration() {
    let source = ".input {$a :string}\n.input {$n :integer}\n.match $a\n* {{{$n} for {$a}}}";
    assert_eq!(english(source, message().arg("a", "x").arg("n", 1234_i64)), "1,234 for x");
}

#[test]
fn catalogs_refuse_what_they_cannot_format_and_say_where() {
    for (source, why) in [
        ("unclosed {$x", "expected `}` at character 13"),
        ("text } here", "`}` in text is written `\\}` at character 6"),
        ("a }} b", "`}` in text is written `\\}` at character 3"),
        ("{{a } b}}", "`}` in text is written `\\}` at character 5"),
        ("{{abc", "a quoted pattern isn't closed with `}}` at character 6"),
        ("\\n", "`\\` escapes only `\\`, `{`, `|` and `}` at character 3"),
        ("{$}", "expected a name at character 3"),
        ("{$x :string|y|}", "expected `}` at character 12"),
        ("{$x :kit:list type}", "expected `=` at character 19"),
        ("{$x :kit:list type=}", "expected a literal at character 20"),
        ("{$x :kit:list type=|a}", "a quoted literal isn't closed with `|` at character 23"),
        ("{x}", "expected `$` at character 2"),
        (
            ".match $x\n* {{x}}",
            "the selector `$x` isn't declared by an `.input` with a function",
        ),
        (
            ".input {$x}\n.match $x\n* {{x}}",
            "the selector `$x` isn't declared by an `.input` with a function",
        ),
        (
            ".input {$a :string}\n.match $b\n* {{x}}",
            "the selector `$b` isn't declared by an `.input` with a function",
        ),
        (".input {$x :string}\n.match\n* {{x}}", "`.match` names no selector at character 28"),
        (".input {$x :string}\n.match $x\na {{a}}", "no variant has only `*` keys"),
        (
            ".input {$x :string}\n.match $x\n* {{a}}\n* {{b}}",
            "two variants have the keys [None]",
        ),
        (
            ".input {$x :string}\n.match $x\na b {{a}}\n* {{b}}",
            "a variant has more than the 1 keys `.match` selects on at character 33",
        ),
        (
            ".input {$a :string}\n.input {$b :string}\n.match $a $b\nx {{x}}\n* * {{y}}",
            "a variant has 1 keys, not the 2 `.match` selects on at character 58",
        ),
        (".input x", "expected `{` at character 8"),
        (
            ".local $x = {$y}\n{{x}}",
            "expected `.input`, `.match` or a quoted pattern at character 1",
        ),
        (
            ".inp {$x :string}\n{{x}}",
            "expected `.input`, `.match` or a quoted pattern at character 1",
        ),
        (
            ".input {$x :string}\n.mat $x\n* {{x}}",
            "expected `.input`, `.match` or a quoted pattern at character 21",
        ),
        ("{{x}} trailing", "unexpected text after the message at character 7"),
        ("{#}", "expected a name at character 3"),
        ("{/}", "expected a name at character 3"),
        ("{$x :}", "expected a name at character 6"),
        ("{$x :kit:}", "expected a name at character 10"),
        ("{$x :string |a|}", "expected a name at character 13"),
        (
            "{$x :kit:list separator=|a\\x|}",
            "`\\` escapes only `\\`, `{`, `|` and `}` at character 29",
        ),
        (".input {x}", "expected `$` at character 9"),
        (".input {$x y}", "expected `}` at character 12"),
        (".input {$x :string}\n.match $ ", "expected a name at character 29"),
        (".input {$x :string}\n.match $x\n= {{x}}", "expected a literal at character 31"),
        (
            ".input {$x :string}\n.match $x\n* {{x",
            "a quoted pattern isn't closed with `}}` at character 36",
        ),
    ] {
        assert_eq!(refused(source), why, "{source}");
    }
}

#[test]
fn formatting_refuses_arguments_and_functions_it_cannot_say() {
    for (source, said, why) in [
        ("{$x}", message(), "no argument `x` was given"),
        ("{$x :number}", message().arg("x", 1_i64), "unknown function `:number`"),
        ("{$x :string u=1}", message().arg("x", "x"), "`:string` takes no option `u`"),
        ("{$n :integer style=x}", message().arg("n", 1_i64), "`:integer` takes no `style=x`"),
        (
            "{$n :integer useGrouping=min2}",
            message().arg("n", 1_i64),
            "`:integer` takes no `useGrouping=min2`",
        ),
        (
            "{$n :kit:bytes useGrouping=never}",
            message().arg("n", 1_i64),
            "`:kit:bytes` takes no `useGrouping=never`",
        ),
        ("{$n :kit:bytes}", message().arg("n", "1"), "the argument `n` isn't a whole number"),
        (
            "{$x :kit:list style=short}",
            message().arg("x", vec!["a"]),
            "`:kit:list` takes no `style=short`",
        ),
        (
            "{$x}",
            message().arg("x", 1_i64),
            "the argument `x` isn't a string: format a count with `:integer`, a list with `:kit:list`",
        ),
        ("{$x :integer}", message().arg("x", "1"), "the argument `x` isn't a whole number"),
        ("{$x :kit:list}", message().arg("x", "a"), "the argument `x` isn't a list"),
        ("{#em}x{/em}", message(), "unknown markup `em`: only `code` is supported"),
        ("{/code}", message(), "`{/code}` closes no `{#code}`"),
        ("{#code}{#code}x{/code}{/code}", message(), "`{#code}` is inside another `{#code}`"),
        ("{#code}x", message(), "`{#code}` isn't closed"),
        ("{#code}x{/em}", message(), "unknown markup `em`: only `code` is supported"),
        (".input {$x :string}\n.match $x\n* {{x}}", message(), "no argument `x` was given"),
        (
            ".input {$n :kit:bytes}\n.match $n\n1 {{one}}\n* {{other}}",
            message().arg("n", 1_i64),
            "the selector `$n` must be declared `:string` or `:integer`",
        ),
        (
            ".input {$n :integer}\n.match $n\none {{one}}\n* {{other}}",
            message().arg("n", "1"),
            "the argument `n` isn't a whole number",
        ),
        (
            ".input {$x :string u=1}\n.match $x\n* {{x}}",
            message().arg("x", "x"),
            "`:string` takes no option `u`",
        ),
        (
            ".input {$x :string}\n.match $x\n* {{x}}",
            message().arg("x", vec!["a"]),
            "the argument `x` isn't a string: format a count with `:integer`, a list with `:kit:list`",
        ),
    ] {
        assert_eq!(failure(source, said), why, "{source}");
    }
    let unknown = catalog("x").unwrap().format(&Message::new("a.c")).unwrap_err();
    assert_eq!(unknown, "The catalog has no message `a.c`");
}

#[test]
fn a_catalog_lists_its_ids_sorted() {
    let catalog = Catalog::new([("b.x".to_owned(), "x".to_owned()), ("a.y".to_owned(), "y".to_owned())]).unwrap();
    assert_eq!(catalog.ids().collect::<Vec<_>>(), ["a.y", "b.x"]);
}
