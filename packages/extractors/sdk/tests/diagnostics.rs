//! Diagnostics a failure points to are kept whole, where the rest keep only their end.

#[cfg(unix)]
#[test]
fn whole_diagnostics_are_kept_whole_ahead_of_the_latest_without_credentials() {
    let request = serde_json::json!({
        "protocolVersion": 0,
        "projection": {"id": "t", "definition": {"id": "t", "extractor": "t"}},
        "repository": {"root": "/", "revision": {"kind": "working-tree", "ref": "working-tree", "commit": "0".repeat(40), "dirty": false}},
        "capabilities": {"trusted": true, "network": false}
    });
    let cx = projections_extractor_sdk::Context::new("t", request).unwrap();
    // More than the 32 KiB the diagnostics keep of their end, as a failed helper's output can be.
    let line = |index: usize| format!("helper line {index:04} {}\n", "x".repeat(60));
    let whole: String = (0..600).map(line).collect();
    assert!(whole.len() > 32 * 1024);
    cx.diagnose_whole(&format!("{whole}from https://user:pj-canary-whole@db.example.test/x"));
    cx.diagnose("warning: a note");
    let diagnostics = cx.diagnostics();
    assert!(diagnostics.starts_with(&line(0)), "{}", &diagnostics[..80]);
    assert!(diagnostics.contains(&line(599)) && diagnostics.ends_with("/x\nwarning: a note\n"));
    assert!(diagnostics.contains("from https://db.example.test/x") && !diagnostics.contains("pj-canary"));
    // A helper that reports its own failure has all its stderr in the run's log, too.
    let cx = projections_extractor_sdk::Context::new("t", cx.request().clone()).unwrap();
    let script = format!(
        "i=0; while [ $i -lt 600 ]; do printf 'helper line %04d {}\\n' $i >&2; i=$((i+1)); done; \\
         echo '{{\"protocolVersion\":0,\"failure\":{{\"summary\":\"The helper failed\"}}}}'; exit 1",
        "x".repeat(60)
    );
    let error = cx
        .tool("/bin/sh")
        .args(["-c".to_owned(), script])
        .dir(std::path::Path::new("/"))
        .env_clear()
        .skip_trust_check()
        .run_reporting()
        .unwrap_err();
    assert_eq!(projections_extractor_sdk::Failed::of(&error).summary, "The helper failed");
    let diagnostics = cx.diagnostics();
    assert!(
        diagnostics.starts_with(&line(0)) && diagnostics.contains(&line(599)),
        "{}",
        &diagnostics[..80]
    );
}
