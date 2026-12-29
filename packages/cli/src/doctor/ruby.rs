//! Whether the machine's Ruby can run a Ruby built-in's program (`rails-schema`'s, `rails-routes'`): its bridge runs
//! `ruby`, the first on `PATH` outside the repository, and only one at least Ruby 3.3 ([`ruby_program::ready`]), so one
//! older, inside the checkout or missing fails every extraction. This finds it as the bridge does, and asks it only for
//! its version.

use projections_extractor_catalog::candidacy::ruby_program;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether the Ruby check, rather than the check of the programs a built-in runs, finds `program`: the bridge's Ruby,
/// found outside the checkout and checked for its version ([`need`]).
pub(crate) fn checks_its_own_ruby(program: &str) -> bool {
    program == ruby_program::LAUNCHER
}

/// Why the Ruby `definition`'s built-in runs its program with (the project at `project`, in the checkout at `root`)
/// can't run it, naming the Ruby to install; `None` when it can, or the built-in runs no Ruby (a snapshot's).
pub(crate) fn need(root: &Path, project: &Path, definition: &Value) -> Option<String> {
    unmet(root, project, definition, std::env::var("PATH").ok().as_deref())
}

/// [`need`], with the search path `path`.
fn unmet(root: &Path, project: &Path, definition: &Value, path: Option<&str>) -> Option<String> {
    let runs_ruby = crate::extractors::programs(definition)
        .iter()
        .any(|program| checks_its_own_ruby(&program.program));
    if !runs_ruby {
        return None;
    }
    let extractor = definition["extractor"].as_str().unwrap_or_default();
    let repositories: Vec<PathBuf> = [root, project]
        .iter()
        .filter_map(|directory| directory.canonicalize().ok())
        .collect();
    let reason = ruby_program::ready(path, &repositories, probe).err()?;
    let (major, minor) = ruby_program::MINIMUM_RUBY;
    Some(format!(
        "{extractor} runs its program with the machine's Ruby {major}.{minor} or newer, on PATH outside the repository, but {reason}: install Ruby {major}.{minor} or newer (https://www.ruby-lang.org/en/downloads/) on PATH, outside the repository"
    ))
}

/// What `ruby` prints for the bridge's version probe, run away from any checkout with only the search path and
/// Windows' system directory; `None` when it doesn't run.
fn probe(ruby: &Path) -> Option<String> {
    super::lookup::asked(
        Command::new(ruby)
            .args(ruby_program::VERSION_PROBE)
            .current_dir(std::env::temp_dir())
            .env_clear()
            .envs(
                ["PATH", "SystemRoot"]
                    .into_iter()
                    .filter_map(|name| Some((name, std::env::var_os(name)?))),
            ),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use std::fs;

    /// A `ruby` on its own directory that prints `version` when asked.
    #[cfg(unix)]
    fn ruby(version: &str) -> tempfile::TempDir {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let ruby = directory.path().join("ruby");
        fs::write(&ruby, format!("#!/bin/sh\nprintf '{version}'\n")).unwrap();
        fs::set_permissions(&ruby, fs::Permissions::from_mode(0o755)).unwrap();
        directory
    }

    #[cfg(unix)]
    #[test]
    fn a_ruby_older_than_the_programs_is_a_need() {
        let checkout = tempfile::tempdir().unwrap();
        let definition = json!({"id": "db", "extractor": "rails-schema", "renderer": "database", "inputs": {}});
        let old = ruby("3.2");
        let path = old.path().to_string_lossy().into_owned();
        let need = super::unmet(checkout.path(), checkout.path(), &definition, Some(&path)).unwrap();
        assert!(
            need.starts_with("rails-schema runs its program with the machine's Ruby 3.3 or newer"),
            "{need}"
        );
        assert!(need.contains("but ruby is Ruby 3.2: install Ruby 3.3 or newer"), "{need}");
        let current = ruby("3.4");
        let path = current.path().to_string_lossy().into_owned();
        assert_eq!(super::unmet(checkout.path(), checkout.path(), &definition, Some(&path)), None);
        // None on PATH, or one only inside the checkout, is a need too.
        let missing = super::unmet(checkout.path(), checkout.path(), &definition, None).unwrap();
        assert!(missing.contains("but ruby isn't on PATH"), "{missing}");
        let held = old.path().to_string_lossy().into_owned();
        let inside = super::unmet(old.path(), old.path(), &definition, Some(&held)).unwrap();
        assert!(inside.contains("only inside the repository"), "{inside}");
    }

    #[cfg(unix)]
    #[test]
    fn rails_routes_needs_the_same_ruby() {
        let checkout = tempfile::tempdir().unwrap();
        let definition = json!({"id": "routes", "extractor": "rails-routes", "renderer": "api", "inputs": {}});
        let old = ruby("3.2");
        let path = old.path().to_string_lossy().into_owned();
        let need = super::unmet(checkout.path(), checkout.path(), &definition, Some(&path)).unwrap();
        assert!(
            need.starts_with("rails-routes runs its program with the machine's Ruby 3.3 or newer"),
            "{need}"
        );
    }

    #[test]
    fn a_built_in_that_runs_no_ruby_needs_none() {
        let checkout = tempfile::tempdir().unwrap();
        let snapshot = json!({"id": "db", "extractor": "rails-schema", "renderer": "database", "inputs": {"snapshot": "db.json"}});
        assert_eq!(super::unmet(checkout.path(), checkout.path(), &snapshot, None), None);
        let files = json!({"id": "files", "extractor": "repository-map", "renderer": "graph"});
        assert_eq!(super::unmet(checkout.path(), checkout.path(), &files, None), None);
    }
}
