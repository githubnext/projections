use super::*;

/// The names and kinds of `xml`'s tags, and its text, trimmed and without the blank.
fn read(xml: &str) -> Vec<String> {
    events(xml)
        .into_iter()
        .filter_map(|event| match event {
            Event::Tag(tag) => Some(format!("{:?} {}", tag.kind, tag.name)),
            Event::Text(text) => Some(text.trim().to_owned()).filter(|text| !text.is_empty()),
        })
        .collect()
}

#[test]
fn tags_are_read_past_comments_cdata_and_declarations() {
    let xml = "<?xml version=\"1.0\"?><!DOCTYPE p><p xmlns=\"x\"><!-- <q> --><![CDATA[<q>]]><r a='>' /><s >t</s ></p>";
    assert_eq!(read(xml), ["Open p", "Empty r", "Open s", "t", "Close s", "Close p"]);
}

#[test]
fn attributes_are_read_by_their_whole_names() {
    let events = events("<PackageReference IncludeAssets=\"runtime\" Include = 'Npgsql' Condition=\"'a' > 'b'\"/>");
    let [Event::Tag(tag)] = events.as_slice() else {
        panic!("one tag: {events:?}")
    };
    assert_eq!(tag.kind, Kind::Empty);
    assert_eq!(tag.attribute("Include").as_deref(), Some("Npgsql"));
    assert_eq!(tag.attribute("IncludeAssets").as_deref(), Some("runtime"));
    assert_eq!(tag.attribute("Condition").as_deref(), Some("'a' > 'b'"));
    assert_eq!(tag.attribute("Remove"), None);
}

#[test]
fn references_are_decoded() {
    assert_eq!(
        decoded("&apos;false&apos; &amp;&lt;&gt;&quot; &#39;&#x27; &unknown; & a"),
        "'false' &<>\" '' &unknown; & a"
    );
    let events = events("<ItemGroup Condition=\"&apos;false&apos;\">");
    let [Event::Tag(tag)] = events.as_slice() else {
        panic!("one tag: {events:?}")
    };
    assert_eq!(tag.attribute("Condition").as_deref(), Some("'false'"));
}
