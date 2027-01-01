use super::*;

/// The record's entry for the start whose purpose is `purpose`.
fn recorded(purpose: &str) -> Started {
    started()
        .into_iter()
        .rfind(|started| started.purpose.as_deref() == Some(purpose))
        .expect("the start is recorded")
}

#[cfg(unix)]
#[test]
fn a_start_is_recorded_with_its_program_purpose_directory_and_end() {
    let directory = tempfile::tempdir().unwrap();
    let mut launched = launch("sh", Some("test a recorded start"));
    launched.args(["-c", "exit 3"]).current_dir(directory.path());
    let (mut child, start) = launched.spawn().unwrap();
    assert_eq!(recorded("test a recorded start").outcome, Outcome::Running);
    start.ended(child.wait().unwrap());
    let started = recorded("test a recorded start");
    assert_eq!(started.program, "sh");
    assert_eq!(started.directory.as_deref(), directory.path().to_str());
    assert_eq!(started.outcome, Outcome::Exited(3));
}

#[test]
fn a_program_that_does_not_start_is_recorded_with_why() {
    let error = launch("projections-no-such-program", Some("test a missing program"))
        .output()
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    let started = recorded("test a missing program");
    assert!(matches!(started.outcome, Outcome::NotStarted(_)), "{started:?}");
    assert_eq!(
        started.directory,
        std::env::current_dir().ok().map(|here| here.to_string_lossy().into_owned())
    );
}
