use super::{message_args, message_catalog, message_json};
use crate::messages::{Arg, Message};
use serde_json::json;

#[test]
fn a_catalog_file_is_an_object_of_message_sources() {
    let catalog = message_catalog(r#"{"b.x": "{$n :integer} things", "a.y": "y"}"#).unwrap();
    assert_eq!(catalog.ids().collect::<Vec<_>>(), ["a.y", "b.x"]);
    assert_eq!(catalog.format(&Message::new("b.x").arg("n", 1000_i64)).unwrap(), "1,000 things");
    assert!(message_catalog("[]").unwrap_err().starts_with("The catalog isn't a JSON object: "));
    assert_eq!(message_catalog(r#"{"a.b": 1}"#).unwrap_err(), "The message `a.b` isn't a string");
    assert_eq!(
        message_catalog(r#"{"a.b": "}"}"#).unwrap_err(),
        "The message `a.b` doesn't parse: `}` in text is written `\\}` at character 1"
    );
}

#[test]
fn a_message_is_written_as_its_id_and_arguments_and_its_arguments_read_back() {
    let message = Message::new("rules.cycle")
        .arg("members", vec!["a", "b"])
        .arg("rule", "acyclic")
        .arg("count", 2_i64);
    let written = json!({"id": "rules.cycle", "args": {"members": ["a", "b"], "rule": "acyclic", "count": 2}});
    assert_eq!(message_json(&message), written);
    assert_eq!(message_args(&written["args"]).unwrap(), message.args);
    assert_eq!(message_args(&json!({})).unwrap(), Default::default());
    assert_eq!(message_args(&json!({"n": -3})).unwrap()["n"], Arg::Integer(-3));
}

#[test]
fn arguments_are_text_whole_numbers_or_lists_of_text() {
    assert_eq!(message_args(&json!([])).unwrap_err(), "A message's arguments aren't a JSON object");
    for value in [json!(1.5), json!(true), json!(null), json!({}), json!(["a", 1])] {
        assert_eq!(
            message_args(&json!({ "x": value })).unwrap_err(),
            "The argument `x` is neither text, a whole number nor a list of text",
            "{value}"
        );
    }
}
