use super::VALIDATION_BYTES;
use crate::artifact::{MAX_NOTICE_CHARS, MAX_NOTICES};
use crate::notice::{Notice, set_on};
use serde_json::json;

#[test]
fn validate_s_json_holds_the_most_notices_with_their_entries_and_words() {
    // Each character JSON escapes the most, in the notice, its entry and its words' argument; the words' IDs and
    // argument names as long as an entry may have them.
    let text = "\u{1}".repeat(MAX_NOTICE_CHARS);
    let id = format!("cli.{}", "a".repeat(124));
    let args: serde_json::Map<String, serde_json::Value> = (0..32)
        .map(|index| (format!("{index:0>64}"), json!(if index == 0 { text.as_str() } else { "" })))
        .collect();
    let words = json!([{"id": id, "args": args}, {"id": id, "args": {}}, {"id": id, "args": {}}, {"id": id, "args": {}}]);
    let notice = Notice::from_entry(&json!({"message": text, "words": words})).unwrap();
    let mut result = json!({"valid": true, "format": "projections.comparison", "reproduced": false});
    set_on(&mut result, &vec![notice; MAX_NOTICES]);
    let printed = serde_json::to_vec(&result).unwrap().len() + 1;
    assert!(printed <= VALIDATION_BYTES, "{printed} > {VALIDATION_BYTES}");
}
