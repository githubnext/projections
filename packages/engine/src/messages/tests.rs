use super::{Catalog, Message};
use serde_json::json;

fn catalog(messages: serde_json::Value) -> Result<Catalog, String> {
    Catalog::parse(&messages.to_string())
}

fn english(source: &str, message: Message) -> String {
    catalog(json!({ (message.id): source })).unwrap().format(&message).unwrap()
}

#[test]
fn text_arguments_and_code_markup_read_as_english() {
    let message = Message::new("a.b").arg("name", "we`b\\").arg("rule", "r");
    assert_eq!(
        english("{#code}{$name}{/code} is {$name :string} ({$rule}).", message),
        "`we\\`b\\\\` is we`b\\ (r)."
    );
    assert_eq!(english("\\{x\\} \\| \\\\", Message::new("a.b")), "{x} | \\");
}

#[test]
fn integers_have_english_thousands_separators() {
    for (count, said) in [(0, "0"), (999, "999"), (1000, "1,000"), (1_234_567, "1,234,567"), (-1000, "-1,000")] {
        assert_eq!(english("{$n :integer}", Message::new("a.b").arg("n", count)), said);
    }
}

#[test]
fn lists_join_as_english_does() {
    let say = |options: &str, items: &[&str]| english(&format!("{{$items :kit:list{options}}}"), Message::new("a.b").arg("items", items));
    assert_eq!(say("", &[]), "");
    assert_eq!(say("", &["a"]), "a");
    assert_eq!(say("", &["a", "b"]), "a and b");
    assert_eq!(say("", &["a", "b", "c"]), "a, b, and c");
    assert_eq!(say(" serial=false", &["a", "b", "c"]), "a, b and c");
    assert_eq!(say(" type=disjunction serial=false", &["a", "b", "c"]), "a, b or c");
    assert_eq!(say(" item=code serial=false", &["a", "b", "c"]), "`a`, `b` and `c`");
    assert_eq!(say(" item=code separator=| → |", &["a", "b", "c"]), "`a` → `b` → `c`");
}

#[test]
fn match_prefers_an_exact_key_in_selector_order_then_star() {
    let source = ".input {$a :string}\n.input {$b :string}\n.match $a $b\nx y {{xy}}\nx * {{x*}}\n* y {{*y}}\n* * {{**}}";
    let say = |a: &str, b: &str| english(source, Message::new("a.b").arg("a", a).arg("b", b));
    assert_eq!(say("x", "y"), "xy");
    assert_eq!(say("x", "z"), "x*");
    assert_eq!(say("w", "y"), "*y");
    assert_eq!(say("w", "z"), "**");
    let declared = ".input {$kind :string}\n.match $kind\n|dev deps| {{{$kind} in development}}\n* {{{$kind}}}";
    assert_eq!(
        english(declared, Message::new("a.b").arg("kind", "dev deps")),
        "dev deps in development"
    );
    assert_eq!(english("{{quoted {$x}}}", Message::new("a.b").arg("x", "x")), "quoted x");
}

#[test]
fn catalogs_refuse_what_they_cannot_format() {
    for source in [
        "unclosed {$x",
        "text } here",
        "\\n",
        ".match $x\n* {{x}}",
        ".input {$x :string}\n.match $x\na {{a}}",
        ".input {$x :string}\n.match $x\n* {{a}}\n* {{b}}",
        ".input {$x :string}\n.match $x\na b {{a}}\n* {{b}}",
        ".local $x = {$y}\n{{x}}",
        "{{x}} trailing",
    ] {
        assert!(catalog(json!({ "a.b": source })).is_err(), "{source}");
    }
    assert!(catalog(json!({"a.b": 1})).is_err());
    let errors = |source: &str, message: Message| catalog(json!({ "a.b": source })).unwrap().format(&message).unwrap_err();
    assert_eq!(errors("{$x}", Message::new("a.b")), "The message `a.b`: no argument `x` was given");
    assert!(errors("{$x :number}", Message::new("a.b").arg("x", 1)).contains("unknown function"));
    assert!(errors("{#em}x{/em}", Message::new("a.b")).contains("unknown markup"));
    assert!(errors("{#code}x", Message::new("a.b")).contains("isn't closed"));
    assert!(errors("{$x :kit:list style=short}", Message::new("a.b").arg("x", ["a"])).contains("takes no"));
    assert!(errors("{$x}", Message::new("a.b").arg("x", 1)).contains("isn't a string"));
    let missing = catalog(json!({})).unwrap().format(&Message::new("a.b")).unwrap_err();
    assert_eq!(missing, "The catalog has no message `a.b`");
}
