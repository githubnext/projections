use super::KeyLines;

#[test]
fn json_keys_have_their_lines_by_pointer() {
    let source = "\u{feff}{\n  \"name\": \"ui\",\n  \"dependencies\": {\n    \"a/b~c\": \"1\", \"say \\\"hi\\\"\": \"2\"\n  },\n  \"list\": [\n    {\"x\": \"{\"},\n    {\"x\": 1}\n  ]\n}\n";
    let lines = KeyLines::json(source);
    assert_eq!(lines.line("/name"), Some(2));
    assert_eq!(lines.line("/dependencies"), Some(3));
    assert_eq!(lines.line("/dependencies/a~1b~0c"), Some(4));
    assert_eq!(lines.line("/dependencies/say \"hi\""), Some(4));
    assert_eq!(lines.line("/list/0/x"), Some(7));
    assert_eq!(lines.line("/list/1/x"), Some(8));
    assert_eq!(lines.line("/missing"), None);
}

#[test]
fn yaml_keys_have_their_lines_by_pointer() {
    let source = "openapi: 3.0.0\npaths:\n  /pets:\n    get:\n      responses:\n        200:\n          description: ok\n    'post': {}\nlist:\n  - name: a\n  - name: b\n";
    let lines = KeyLines::yaml(source);
    assert_eq!(lines.line("/openapi"), Some(1));
    assert_eq!(lines.line("/paths/~1pets"), Some(3));
    assert_eq!(lines.line("/paths/~1pets/get"), Some(4));
    assert_eq!(lines.line("/paths/~1pets/get/responses/200"), Some(6));
    assert_eq!(lines.line("/paths/~1pets/post"), Some(8));
    assert_eq!(lines.line("/list/1/name"), Some(11));
}

#[test]
fn nearest_falls_back_to_the_enclosing_key() {
    let lines = KeyLines::yaml("components:\n  schemas:\n    Pet:\n      allOf: []\n");
    assert_eq!(lines.nearest("/components/schemas/Pet/properties/id"), Some(3));
    assert_eq!(lines.nearest("/elsewhere"), None);
}

#[test]
fn unreadable_documents_have_no_lines() {
    assert_eq!(KeyLines::json("not json"), KeyLines::default());
    assert_eq!(KeyLines::yaml("a: [\n"), KeyLines::default());
}

#[test]
fn a_key_read_again_replaces_the_earlier_one_and_what_it_held() {
    let lines = KeyLines::yaml("1:\n  old: x\n'1':\n  new: y\n");
    assert_eq!(lines.line("/1"), Some(3));
    assert_eq!(lines.line("/1/new"), Some(4));
    assert_eq!(lines.line("/1/old"), None);
}
