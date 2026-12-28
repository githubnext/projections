//! Which TypeScript files the built-in reads without `inputs.sources`, as `projections explore` judges them without Node:
//! the same rules as the TypeScript library's discovery (`@githubnext/projections-sdk/extractors/nestjs-routes`'s
//! `discovered`).

/// Folders whose controllers describe no application of the repository's: dependencies, build output, tests, fixtures
/// and examples.
const IGNORED: [&str; 14] = [
    "node_modules",
    "dist",
    "build",
    "out",
    "coverage",
    "test",
    "tests",
    "__tests__",
    "__mocks__",
    "e2e",
    "fixtures",
    "examples",
    "vendor",
    "tmp",
];

/// Whether `path` is TypeScript source: `.ts`, `.mts` or `.cts`, not a declaration file.
pub fn source_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    [".ts", ".mts", ".cts"].iter().any(|extension| name.ends_with(extension))
        && ![".d.ts", ".d.mts", ".d.cts"].iter().any(|extension| name.ends_with(extension))
}

/// Whether `path` is a test file: `*.spec.ts`, `*.test.ts`, `*.e2e-spec.ts`.
fn test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    [".spec.", ".test.", ".e2e-spec."].iter().any(|kind| name.contains(kind))
}

/// Whether `path` is under a folder [`IGNORED`] names.
fn ignored(path: &str) -> bool {
    path.split('/').rev().skip(1).any(|folder| IGNORED.contains(&folder))
}

/// Whether discovery reads `path`: TypeScript source outside tests and ignored folders.
pub fn discovered(path: &str) -> bool {
    source_file(path) && !test_file(path) && !ignored(path)
}

#[cfg(test)]
mod tests {
    use super::discovered;

    #[test]
    fn discovery_reads_application_source_only() {
        assert!(discovered("src/orders/orders.controller.ts"));
        assert!(discovered("apps/api/src/main.mts"));
        assert!(!discovered("src/orders/orders.controller.spec.ts"));
        assert!(!discovered("test/app.e2e-spec.ts"));
        assert!(!discovered("node_modules/@nestjs/common/index.d.ts"));
        assert!(!discovered("dist/orders/orders.controller.js"));
        assert!(!discovered("src/types.d.ts"));
        assert!(!discovered("src/__tests__/orders.ts"));
    }
}
