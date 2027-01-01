use super::*;

#[test]
fn by_default_a_summary_is_only_the_sdks_words() {
    let error = anyhow::anyhow!("the file is empty").context("Cannot read s3cr3t.yaml");
    assert_eq!(Failed::summarized(&error, Summaries::Sdk).summary, "The extractor failed");
    assert_eq!(
        Failed::summarized(&error, Summaries::Messages).summary,
        "Cannot read s3cr3t.yaml: the file is empty"
    );
    let said = fail("Nothing to read", None).context("Cannot read s3cr3t.yaml");
    assert_eq!(Failed::summarized(&said, Summaries::Sdk).summary, "Nothing to read");
}

#[test]
fn a_tool_that_never_started_says_only_which() {
    let argv = ["/nonexistent/tool".to_owned()];
    let missing = crate::process::bounded(&argv, std::path::Path::new("/"), None, &Default::default(), 10, None).unwrap_err();
    let error = missing.context("Token s3cr3t-wrapper failed");
    assert_eq!(
        Failed::summarized(&error, Summaries::Sdk).summary,
        "Could not start /nonexistent/tool"
    );
}

#[cfg(unix)]
#[test]
fn a_summary_cut_to_its_bound_has_no_words_which_would_say_more() {
    let exited = ["/bin/sh", "-c", "exit 3"].map(str::to_owned);
    let failure = || crate::process::bounded(&exited, std::path::Path::new("/"), None, &Default::default(), 10, None).unwrap_err();
    let short = Failed::summarized(&purposed(Some("Building"), failure()), Summaries::Sdk);
    assert_eq!(short.words.len(), 2, "{short:?}");
    let long = Failed::summarized(&purposed(Some(&"Building ".repeat(120)), failure()), Summaries::Sdk);
    assert!(long.summary.ends_with('…'), "{}", long.summary);
    assert!(long.words.is_empty(), "{:?}", long.words);
    let tool = format!("/{}", "t".repeat(1100));
    let missing = crate::process::bounded(&[tool], std::path::Path::new("/"), None, &Default::default(), 10, None).unwrap_err();
    let unstarted = Failed::summarized(&missing, Summaries::Sdk);
    assert!(unstarted.summary.ends_with('…'), "{}", unstarted.summary);
    assert!(unstarted.words.is_empty(), "{:?}", unstarted.words);
}

#[cfg(unix)]
#[test]
fn a_purpose_leads_either_summary_once_and_the_tool_s_error_stays_its_root() {
    let argv = ["/nonexistent/tool".to_owned()];
    let missing = crate::process::bounded(&argv, std::path::Path::new("/"), None, &Default::default(), 10, None).unwrap_err();
    let purposed_twice = purposed(Some(" Reading\tthe\n packages "), purposed(Some("Reading the packages"), missing));
    let error = crate::tool_failure("/nonexistent/tool", purposed_twice);
    assert!(error.downcast_ref::<crate::process::NotStarted>().is_some(), "{error:#}");
    assert_eq!(
        Failed::summarized(&error, Summaries::Sdk).summary,
        "Reading the packages failed: Could not start /nonexistent/tool"
    );
    let shared = Failed::of(&error).summary;
    assert!(
        shared.starts_with("Reading the packages failed: Extractor tool /nonexistent/tool failed"),
        "{shared}"
    );
    assert_eq!(shared.matches("Reading the packages").count(), 1, "{shared}");
    let exited = ["/bin/sh", "-c", "exit 3"].map(str::to_owned);
    let failure = crate::process::bounded(&exited, std::path::Path::new("/"), None, &Default::default(), 10, None).unwrap_err();
    let error = purposed(Some("Building the application"), failure);
    assert!(error.downcast_ref::<crate::Failure>().is_some());
    assert_eq!(
        Failed::summarized(&error, Summaries::Sdk).summary,
        "Building the application failed: /bin/sh exited with exit code 3"
    );
    let wordy = ["/bin/sh", "-c", "echo too much"].map(str::to_owned);
    let over = crate::process::bounded(&wordy, std::path::Path::new("/"), None, &Default::default(), 1, None).unwrap_err();
    assert!(purposed(Some("Listing"), over).downcast_ref::<crate::TooMuchOutput>().is_some());
}

#[test]
fn a_failure_a_purposed_tool_reported_is_led_by_its_purpose() {
    let error = purposed(
        Some("Reading the helper's answer"),
        fail("The helper failed", Some(Diagnostic::new("why"))),
    );
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(failed.summary, "Reading the helper's answer failed: The helper failed");
    assert_eq!(failed.first, Some(Diagnostic::new("why")));
}

#[test]
fn a_blank_purpose_is_none() {
    for blank in [None, Some(""), Some(" \n\t ")] {
        let error = purposed(blank, anyhow::anyhow!("Cannot read the schema"));
        assert_eq!(Failed::summarized(&error, Summaries::Sdk).summary, "The extractor failed");
        assert_eq!(Failed::of(&error).summary, "Cannot read the schema");
    }
}

#[test]
fn a_failure_reads_as_its_summary_then_its_first_located_error() {
    let first = Diagnostic::new("Object literal may only specify known properties")
        .at("src/plugins/build.ts", Some(924))
        .code("TS2353");
    let failed = Failed {
        summary: "TypeScript reported 12 errors in the sources it reads".into(),
        first: Some(first),
        words: Vec::new(),
    };
    assert_eq!(
        failed.to_string(),
        "TypeScript reported 12 errors in the sources it reads. First: src/plugins/build.ts:924 TS2353: Object literal may only specify known properties"
    );
    let report = failure_report(&failed, &[Diagnostic::new("slow")]);
    let (read, warnings) = read_failure_report(report.to_string().as_bytes()).expect("a report");
    assert_eq!((read, warnings), (failed, vec![Diagnostic::new("slow")]));
}

#[test]
fn the_envelope_keeps_the_summary_location_and_code_and_leaves_the_tool_s_message() {
    let failed = Failed {
        summary: "The build of App.csproj failed with 2 errors".into(),
        first: Some(Diagnostic::new("pj-canary-message").at("src/App.cs", Some(12)).code("CS0103")),
        words: Vec::new(),
    };
    assert_eq!(
        failed.envelope(),
        "The build of App.csproj failed with 2 errors. First: src/App.cs:12 CS0103"
    );
    let unlocated = Failed {
        summary: "It failed.".into(),
        first: Some(Diagnostic::new("pj-canary-message")),
        words: Vec::new(),
    };
    assert_eq!(unlocated.envelope(), "It failed.");
}

#[test]
fn a_failed_tool_s_output_is_no_part_of_the_failure_an_error_reports() {
    let tool = crate::Failure {
        message: "dotnet exited with exit code 1".into(),
        stdout: b"pj-canary-stdout".to_vec(),
        stderr: b"Unhandled exception: pj-canary-stderr".to_vec(),
        words: Vec::new(),
    };
    let error = anyhow::Error::new(tool).context("Extractor tool dotnet failed");
    assert!(format!("{error:#}").contains("pj-canary-stderr"), "the run's log keeps it");
    // Sharing its messages, the error says the context's words and the tool's, never what the tool wrote.
    let failed = Failed::of(&error);
    assert_eq!(failed.summary, "Extractor tool dotnet failed: dotnet exited with exit code 1");
    assert!(!failed.to_string().contains("pj-canary"), "{failed}");
    // In the SDK's words, only the tool's.
    assert_eq!(Failed::summarized(&error, Summaries::Sdk).summary, "dotnet exited with exit code 1");
    // A failure the extractor reported is reported as it is, the context around it aside.
    let reported = fail("It failed", Some(Diagnostic::new("why"))).context("outer");
    assert_eq!(Failed::of(&reported).to_string(), "It failed. First: why");
    let added = anyhow::anyhow!("pj-canary-inner").context(Failed {
        summary: "It failed".into(),
        first: None,
        words: Vec::new(),
    });
    assert_eq!(Failed::of(&added).to_string(), "It failed");
}

#[test]
fn what_isnt_a_failure_report_is_none_and_bad_fields_are_left_out() {
    assert_eq!(read_failure_report(b"not json"), None);
    assert_eq!(read_failure_report(br#"{"protocolVersion":0,"schema":"graph/v0"}"#), None);
    assert_eq!(read_failure_report(br#"{"protocolVersion":0,"failure":{"summary":"  "}}"#), None);
    let (failed, _) =
        read_failure_report(br#"{"protocolVersion":0,"failure":{"summary":"It failed","first":{"message":"x","line":0,"path":7}}}"#)
            .expect("a report");
    assert_eq!(failed.first, Some(Diagnostic::new("x")));
    assert_eq!(failed.to_string(), "It failed. First: x");
}

#[test]
fn a_field_s_credentials_are_removed_before_it_is_cut() {
    // Cut first, the field would keep the start of the password and lose the `@host` that marks it as one.
    let text = format!("{} https://user:pj-canary-password@example.test/x", "x".repeat(MAX_TEXT_CHARS - 24));
    let report = json!({"protocolVersion": 0, "failure": {"summary": text, "first": {"message": text}}});
    let (failed, _) = read_failure_report(report.to_string().as_bytes()).expect("a report");
    for field in [&failed.summary, &failed.first.as_ref().expect("a first error").message] {
        assert!(!field.contains("pj-canary") && !field.contains("user:"), "{field}");
    }
    let error = anyhow::anyhow!(text);
    assert!(!Failed::of(&error).summary.contains("pj-canary"));
}

#[test]
fn a_read_summary_cut_to_its_bound_drops_its_words() {
    let words = json!([{"id": "sdk.tool-failed", "args": {"tool": "t"}}]);
    let read = |summary: String| {
        let report = json!({"protocolVersion": 0, "failure": {"summary": summary, "words": words}});
        read_failure_report(report.to_string().as_bytes()).expect("a report").0
    };
    assert_eq!(read("Extractor tool t failed".to_owned()).words.len(), 1);
    let long = read(format!("Extractor tool {} failed", "t".repeat(MAX_TEXT_CHARS)));
    assert!(long.summary.ends_with('…'), "{}", long.summary);
    assert!(long.words.is_empty(), "{:?}", long.words);
}

#[test]
fn warnings_come_off_an_extraction() {
    let mut document = json!({"protocolVersion": 0, "warnings": [{"message": "a", "path": "x.ts", "line": 2}, {"message": ""}]});
    let warnings = take_warnings(document.as_object_mut().expect("an object"));
    assert_eq!(warnings, vec![Diagnostic::new("a").at("x.ts", Some(2))]);
    assert_eq!(document, json!({"protocolVersion": 0}));
}
