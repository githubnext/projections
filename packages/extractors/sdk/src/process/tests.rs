use super::Failure;

#[test]
fn a_long_stderr_keeps_its_end() {
    let written = format!("{}error: the last line\n", "warning: deprecated\n".repeat(20_000));
    let kept = String::from_utf8(super::tail(written.as_bytes(), super::MAX_STDERR)).unwrap();
    assert!(
        kept.starts_with(&format!("{}warning: deprecated\n", super::OMITTED)),
        "{}",
        &kept[..80]
    );
    assert!(kept.ends_with("error: the last line\n"));
    // The 64 KiB kept begin 5 bytes into a 20-byte line, whose other 15 bytes are left out.
    assert_eq!(kept.len(), super::OMITTED.len() + super::MAX_STDERR - 15);
    assert_eq!(super::tail(&b"short"[..], super::MAX_STDERR), b"short");
}

#[test]
fn a_long_stderr_cut_inside_a_url_s_userinfo_keeps_none_of_it() {
    // One line longer than what is kept, whose cut falls inside a URL's password: kept from there, it would begin
    // with the end of the password and no `https://` to mark it as one.
    let url = "https://user:pj-canary-0123456789-pj-canary@example.test/x";
    let line = format!("{url}{} the end\n", "y".repeat(super::MAX_STDERR - url.len() + 20));
    let kept = String::from_utf8(super::tail(line.as_bytes(), super::MAX_STDERR)).unwrap();
    assert_eq!(kept, format!("{}the end\n", super::OMITTED));
    // With no whitespace after the cut, or only a final newline, all that is kept is the end of that word: none of it.
    let ys = "y".repeat(super::MAX_STDERR - url.len() + 20);
    for written in [format!("{url}{ys}"), format!("{url}{}\n", &ys[1..])] {
        assert_eq!(super::tail(written.as_bytes(), super::MAX_STDERR), super::OMITTED.as_bytes());
    }
    // A Windows line ending keeps only its last byte, none of the word.
    let written = format!("{url}{}\r\n", &ys[2..]);
    assert_eq!(
        super::tail(written.as_bytes(), super::MAX_STDERR),
        format!("{}\n", super::OMITTED).as_bytes()
    );
    // Cut where a line begins, the line is kept whole.
    let lines = format!("{}\n{}\n", "a".repeat(10), "b".repeat(super::MAX_STDERR - 1));
    let kept = String::from_utf8(super::tail(lines.as_bytes(), super::MAX_STDERR)).unwrap();
    assert_eq!(kept, format!("{}{}\n", super::OMITTED, "b".repeat(super::MAX_STDERR - 1)));
}

#[cfg(unix)]
#[test]
fn a_tool_that_writes_a_long_stderr_runs_to_the_end() {
    let script = "i=0; while [ $i -lt 4000 ]; do echo 'warning: a long line of build output'; i=$((i+1)); done >&2; echo done";
    let argv = ["/bin/sh", "-c", script].map(str::to_owned);
    let output = super::bounded(&argv, std::path::Path::new("/"), None, &Default::default(), super::MAX_STDOUT, None).unwrap();
    assert_eq!(output.stdout, "done\n");
    assert!(output.stderr.starts_with(super::OMITTED));
}

#[cfg(unix)]
#[test]
fn a_tool_over_its_output_limit_says_how_much_it_wrote_and_what_raises_the_limit() {
    let run = |script: &str, limit: usize| {
        let argv = ["/bin/sh", "-c", script].map(str::to_owned);
        super::bounded(&argv, std::path::Path::new("/"), None, &Default::default(), limit, None).unwrap_err()
    };
    // Counted to the end, though only the limit is kept, and reported whatever the exit status.
    let error = run("head -c 3000 /dev/zero; exit 3", 1024);
    let over = error.downcast_ref::<super::TooMuchOutput>().expect("an output limit error");
    assert_eq!((over.limit, over.written), (1024, Some(3000)));
    let message = error.to_string();
    assert!(
        message.starts_with("/bin/sh wrote 3000 bytes (2 KiB) to stdout, more than the extraction's limit of 1024 bytes (1 KiB)")
            && message.contains("set execution.maxOutputBytes to at least 3000 (it may be up to 134217728, 128 MiB)"),
        "{message}"
    );
    // Past the ceiling no setting helps: the tool is stopped and the projection must narrow.
    let error = run(&format!("head -c {} /dev/zero; exec sleep 30", super::MAX_STDOUT + 1), 1024);
    let over = error.downcast_ref::<super::TooMuchOutput>().unwrap();
    assert_eq!(over.written, None);
    assert!(
        error.to_string().contains("the most execution.maxOutputBytes may allow: narrow"),
        "{error}"
    );
    // Exactly the limit is fine.
    let argv = ["/bin/sh", "-c", "head -c 1024 /dev/zero"].map(str::to_owned);
    let output = super::bounded(&argv, std::path::Path::new("/"), None, &Default::default(), 1024, None).unwrap();
    assert_eq!(output.stdout.len(), 1024);
}

fn failure(stdout: &str, stderr: &str) -> String {
    Failure {
        message: "mvnw exited with exit code 1".into(),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
        words: Vec::new(),
    }
    .to_string()
}

#[test]
fn a_failure_says_what_the_tool_said_on_stderr_else_stdout() {
    assert_eq!(
        failure("progress\n", "error: no JDK\n"),
        "mvnw exited with exit code 1: error: no JDK\n"
    );
    // Maven and `dotnet restore` report errors on stdout.
    assert_eq!(
        failure("[ERROR] Failed to execute goal\n", " \n"),
        "mvnw exited with exit code 1: [ERROR] Failed to execute goal\n"
    );
    let long = format!(
        "{}App.csproj : error NU1301: Unable to load the service index\n",
        "  Determining projects to restore...\n".repeat(1_000)
    );
    let said = failure(&long, "");
    assert!(
        said.starts_with("mvnw exited with exit code 1: [earlier output omitted]\n  Determining"),
        "{said}"
    );
    assert!(said.ends_with("App.csproj : error NU1301: Unable to load the service index\n"));
    assert!(said.len() < 3200, "{said}");
}

#[test]
fn the_end_of_a_long_text_starts_at_a_line() {
    assert_eq!(super::end("short", 10), "short");
    assert_eq!(super::end("one\ntwo\nthree\n", 8), "[earlier output omitted]\nthree\n");
    assert_eq!(super::end("one\ntwo\n", 4), "[earlier output omitted]\ntwo\n");
    // A last line longer than the limit is cut; a character never is.
    assert_eq!(super::end("ééé", 3), "[earlier output omitted]\né");
}

#[cfg(unix)]
#[test]
fn a_failure_after_a_long_stderr_shows_its_error() {
    let script = "i=0; while [ $i -lt 4000 ]; do echo 'warning: a long line of build output'; i=$((i+1)); done >&2; echo 'error: the last line' >&2; exit 1";
    let argv = ["/bin/sh", "-c", script].map(str::to_owned);
    let error = super::bounded(&argv, std::path::Path::new("/"), None, &Default::default(), super::MAX_STDOUT, None).unwrap_err();
    let error = error.context("Extractor tool /bin/sh failed");
    let shown = format!("{error:#}");
    assert!(
        shown.ends_with("warning: a long line of build output\nerror: the last line\n"),
        "{shown}"
    );
    // The runner shows the first 4,096 characters of an extractor's stderr, its error first.
    assert!(shown.chars().count() < 4096 - 512, "{}", shown.len());
}

#[cfg(unix)]
#[test]
fn a_tools_output_is_bounded_by_the_definitions_output_limit() {
    let context = |execution: serde_json::Value| {
        let request = serde_json::json!({
            "protocolVersion": 0,
            "projection": {"id": "t", "definition": {"id": "t", "extractor": "t", "execution": execution}},
            "repository": {"root": "/", "revision": {"kind": "working-tree", "ref": "working-tree", "commit": "0".repeat(40), "dirty": false}},
            "capabilities": {"trusted": true, "network": false}
        });
        crate::Context::new("t", request).unwrap()
    };
    assert_eq!(context(serde_json::json!({})).max_tool_output(), super::DEFAULT_STDOUT);
    assert_eq!(
        context(serde_json::json!({"maxOutputBytes": u64::MAX})).max_tool_output(),
        super::MAX_STDOUT
    );
    let cx = context(serde_json::json!({"maxOutputBytes": 1000}));
    let error = cx
        .tool("/bin/sh")
        .args(["-c", "head -c 2000 /dev/zero"])
        .dir("/")
        .skip_trust_check()
        .run()
        .unwrap_err();
    let shown = format!("{error:#}");
    // Too much output, not a missing tool.
    assert!(
        shown.starts_with("Extractor tool /bin/sh failed: /bin/sh wrote 2000 bytes")
            && shown.contains("limit of 1000 bytes")
            && shown.contains("set execution.maxOutputBytes to at least 2000"),
        "{shown}"
    );
    assert!(!shown.contains("install"), "{shown}");
}

#[cfg(unix)]
#[test]
fn diagnostics_keep_the_latest() {
    let request = serde_json::json!({
        "protocolVersion": 0,
        "projection": {"id": "t", "definition": {"id": "t", "extractor": "t"}},
        "repository": {"root": "/", "revision": {"kind": "working-tree", "ref": "working-tree", "commit": "0".repeat(40), "dirty": false}},
        "capabilities": {"trusted": true, "network": false}
    });
    let cx = crate::Context::new("t", request).unwrap();
    cx.diagnose("an early note");
    cx.tool("/bin/sh")
        .args([
            "-c",
            "i=0; while [ $i -lt 2000 ]; do echo 'warning: a long line of build output' >&2; i=$((i+1)); done",
        ])
        .dir("/")
        .env_clear()
        .skip_trust_check()
        .run_reporting()
        .unwrap();
    cx.diagnose("error: the last line");
    let diagnostics = cx.diagnostics();
    assert!(diagnostics.starts_with(super::OMITTED), "{}", &diagnostics[..80]);
    assert!(diagnostics.ends_with("warning: a long line of build output\nerror: the last line\n"));
    assert!(diagnostics.len() <= 32 * 1024 + super::OMITTED.len());
}

#[test]
fn a_long_one_line_diagnostic_s_credentials_are_removed_before_it_is_cut() {
    // An absolute root on every platform (`/` isn't one on Windows); the test runs nothing in it.
    let root = tempfile::tempdir().unwrap();
    let request = serde_json::json!({
        "protocolVersion": 0,
        "projection": {"id": "t", "definition": {"id": "t", "extractor": "t"}},
        "repository": {"root": root.path(), "revision": {"kind": "working-tree", "ref": "working-tree", "commit": "0".repeat(40), "dirty": false}},
        "capabilities": {"trusted": true, "network": false}
    });
    let cx = crate::Context::new("t", request).unwrap();
    // One line longer than the diagnostics keep, whose cut falls inside a URL's password: cut first, they would
    // keep the end of the password without the `https://` that marks it as one.
    // Cut first, the 32 KiB kept would start with the password's last word; without its credentials, the line is
    // still one byte longer than that.
    let url = "https://user:pj-canary-0123456789-pj-canary-0123456789-pj-canary@example.test/x";
    let line = format!("{url}{}", "y".repeat(32 * 1024 - url.len() + 57));
    cx.diagnose(&line);
    let diagnostics = cx.diagnostics();
    assert!(diagnostics.starts_with(super::OMITTED), "{}", &diagnostics[..80]);
    assert!(!diagnostics.contains("canary"), "{}", &diagnostics[..80]);
}
