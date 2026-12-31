/// Granted values must be the user's own ([`super::Runner::environment`]), so nothing but a test may supply them with
/// [`super::Runner::with_variables`]: a call anywhere else in the workspace's Rust fails this, until its values are
/// shown to be the user's and it is listed here.
#[test]
fn only_tests_supply_granted_values() {
    // A test file: a `tests` directory's, a `tests.rs` or a `*_tests.rs`.
    fn test_file(path: &std::path::Path) -> bool {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        path.components().any(|component| component.as_os_str() == "tests") || name == "tests.rs" || name.ends_with("_tests.rs")
    }
    fn rust_files(directory: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(directory).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if entry.file_type().unwrap().is_dir() {
                if name != "node_modules" && name != "target" && !name.to_string_lossy().starts_with('.') {
                    rust_files(&path, found);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    // Calls in a source file allowed after its test module starts: (file, the line that starts it).
    const IN_TEST_MODULES: [(&str, &str); 1] = [("src/runtime/mod.rs", "mod environment_tests {")];
    let crate_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let packages = crate_root.parent().unwrap();
    let mut files = Vec::new();
    rust_files(packages, &mut files);
    let mut callers = Vec::new();
    for file in files.iter().filter(|file| !test_file(file.strip_prefix(packages).unwrap())) {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let start = IN_TEST_MODULES
            .iter()
            .find(|(allowed, _)| crate_root.join(allowed) == *file)
            .and_then(|(_, marker)| text.find(marker))
            .unwrap_or(text.len());
        if text[..start].contains(".with_variables(") {
            callers.push(file.display().to_string());
        }
    }
    assert!(callers.is_empty(), "with_variables called outside tests: {callers:?}");
}
