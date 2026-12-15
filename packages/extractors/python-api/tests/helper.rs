//! The helper the library runs imports nothing of the examined repository: only the standard library and itself.

use projections_extractor_python_api::constants::HELPER_DIRECTORY;
use std::fs;
use std::path::Path;

#[test]
fn the_helper_imports_only_the_standard_library_and_itself() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(HELPER_DIRECTORY);
    let mut modules: Vec<String> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|name| name.strip_suffix(".py").map(str::to_owned))
        .collect();
    modules.sort();
    for module in &modules {
        let source = fs::read_to_string(directory.join(format!("{module}.py"))).unwrap();
        for line in source
            .lines()
            .filter(|line| line.starts_with("import ") || line.starts_with("from "))
        {
            let imported = line.split_whitespace().nth(1).unwrap();
            assert!(
                HELPER_STANDARD_LIBRARY.contains(&imported) || modules.iter().any(|module| module == imported),
                "{module}.py imports {imported}"
            );
        }
    }
}

/// The standard library modules the helper may import.
const HELPER_STANDARD_LIBRARY: [&str; 5] = ["__future__", "ast", "json", "os", "sys"];
