use super::{CATALOG, EXTRACTOR_FAILED, IDS, catalog, english};
use crate::report::StructuredMessage;
use crate::{Failed, Summaries};
use projections_engine::message_args;
use projections_engine::messages::Message;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Sample arguments for each message, with the English the SDKs write for them.
const SAMPLES: &str = include_str!("../../tests/fixtures/messages.json");

#[test]
fn the_catalog_holds_every_id_the_sdk_emits_and_each_is_the_sdks() {
    let ids: BTreeSet<&str> = catalog().ids().collect();
    assert!(IDS.iter().all(|id| ids.contains(id)), "{ids:?}");
    assert!(ids.iter().all(|id| id.starts_with("sdk.")), "{ids:?}");
    let source: serde_json::Map<String, Value> = serde_json::from_str(CATALOG).unwrap();
    assert_eq!(source.len(), ids.len());
}

#[test]
fn each_message_formats_its_samples_as_the_sdks_write_them() {
    let samples: Value = serde_json::from_str(SAMPLES).unwrap();
    let mut sampled = BTreeSet::new();
    for case in samples["cases"].as_array().unwrap() {
        let id = catalog()
            .ids()
            .find(|id| case["id"] == *id)
            .expect("a sample's ID is in the catalog");
        sampled.insert(id);
        let message = Message {
            id,
            args: message_args(&case["args"]).unwrap(),
        };
        assert_eq!(english(&message), case["english"], "{id}");
    }
    assert_eq!(sampled, catalog().ids().collect(), "every message has a sample");
}

#[test]
fn the_shared_words_are_the_contracts() {
    assert_eq!(
        english(&Message::new(EXTRACTOR_FAILED)),
        crate::contract::messages::EXTRACTOR_FAILED
    );
}

/// `failed`'s words as a report carries them.
fn words(failed: &Failed) -> Value {
    failed.json()["words"].clone()
}

#[cfg(unix)]
fn ran(script: &str) -> anyhow::Error {
    let argv = ["/bin/sh", "-c", script].map(str::to_owned);
    crate::process::bounded(&argv, std::path::Path::new("/"), None, &Default::default(), 1024, None).unwrap_err()
}

#[cfg(unix)]
#[test]
fn a_tool_s_ending_is_said_in_the_sdks_words_led_by_its_purpose() {
    let failed = Failed::summarized(&crate::report::purposed(Some("Building the app"), ran("exit 3")), Summaries::Sdk);
    assert_eq!(failed.summary, "Building the app failed: /bin/sh exited with exit code 3");
    assert_eq!(
        words(&failed),
        json!([
            {"id": "sdk.purpose-failed", "args": {"purpose": "Building the app"}},
            {"id": "sdk.tool-exited", "args": {"tool": "/bin/sh", "code": 3}},
        ])
    );
    let failed = Failed::summarized(&ran("kill -KILL $$"), Summaries::Sdk);
    assert_eq!(failed.summary, "/bin/sh was stopped by SIGKILL");
    assert_eq!(
        words(&failed),
        json!([{"id": "sdk.tool-stopped", "args": {"tool": "/bin/sh", "by": "name", "signal": "SIGKILL"}}])
    );
    let failed = Failed::summarized(&ran("head -c 3000 /dev/zero"), Summaries::Sdk);
    assert_eq!(words(&failed)[0]["args"]["over"], "extraction");
    assert_eq!(words(&failed)[0]["args"]["written"], 3000);
}

#[test]
fn a_tool_that_never_started_and_an_error_without_words_say_the_sdks() {
    let argv = ["/nonexistent/tool".to_owned()];
    let missing = crate::process::bounded(&argv, std::path::Path::new("/"), None, &Default::default(), 10, None).unwrap_err();
    let failed = Failed::summarized(&missing, Summaries::Sdk);
    assert_eq!(failed.summary, "Could not start /nonexistent/tool");
    assert_eq!(
        words(&failed),
        json!([{"id": "sdk.tool-not-started", "args": {"tool": "/nonexistent/tool"}}])
    );
    let failed = Failed::summarized(&anyhow::anyhow!("Cannot read s3cr3t.yaml"), Summaries::Sdk);
    assert_eq!(words(&failed), json!([{"id": "sdk.extractor-failed", "args": {}}]));
}

#[test]
fn words_that_aren_t_the_sdks_are_none() {
    // An author's own summary, and messages the extractor chose to share.
    let reported = crate::fail("Nothing to read", None).context("outer");
    assert_eq!(Failed::summarized(&reported, Summaries::Sdk).words, Vec::new());
    let purposed = crate::report::purposed(Some("Reading"), crate::fail("The helper failed", None));
    assert_eq!(Failed::summarized(&purposed, Summaries::Sdk).words, Vec::new());
    let shared = anyhow::anyhow!("the file is empty").context("Cannot read the schema");
    assert_eq!(Failed::summarized(&shared, Summaries::Messages).words, Vec::new());
    assert!(Failed::summarized(&shared, Summaries::Messages).json().get("words").is_none());
}

#[test]
fn a_report_s_words_are_read_whole_or_not_at_all() {
    let failed = Failed::summarized(&anyhow::anyhow!("x"), Summaries::Sdk);
    let report = crate::failure_report(&failed, &[]);
    let (read, _) = crate::read_failure_report(report.to_string().as_bytes()).unwrap();
    assert_eq!(read, failed);
    let read = |words: Value| {
        let report = json!({"protocolVersion": 0, "failure": {"summary": "It failed", "words": words}});
        crate::read_failure_report(report.to_string().as_bytes()).unwrap().0.words
    };
    let message = json!({"id": "sdk.tool-exited", "args": {"tool": "npm", "code": 1}});
    assert_eq!(read(json!([message])).len(), 1);
    // A malformed message, a list too long, an ID of another shape: the summary stands alone.
    for words in [
        json!([message, {"id": "sdk.x", "args": {"a": {"b": 1}}}]),
        json!([message, message, message, message, message]),
        json!([{"id": "Not.An.Id", "args": {}}]),
        json!([{"id": "sdk", "args": {}}]),
        json!("sdk.tool-exited"),
    ] {
        assert_eq!(read(words.clone()), Vec::<StructuredMessage>::new(), "{words}");
    }
    // Its text is bounded and without credentials, as a summary is.
    let long = format!("https://user:pj-canary@example.test/{}", "x".repeat(2000));
    let words = read(json!([{"id": "sdk.tool-not-started", "args": {"tool": long}}]));
    let crate::MessageArg::Text(tool) = &words[0].args["tool"] else {
        panic!("a text argument")
    };
    assert!(!tool.contains("pj-canary") && tool.ends_with('…'), "{tool}");
}
