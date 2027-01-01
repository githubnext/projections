//! Whether the machine's Ruby can run a Ruby built-in's program (`rails-schema`'s, `rails-routes'`): its bridge runs
//! `ruby`, the first on `PATH` outside the repository, and only one at least Ruby 3.3 ([`ruby_program::ready`]), so one
//! older, inside the checkout or missing fails every extraction. This finds it as the bridge does, and asks it only for
//! its version.

use projections_extractor_catalog::candidacy::ruby_program;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The built-ins whose program the Ruby bridge runs. Interim, while the CLI bundles them
/// (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`).
const BRIDGED: [&str; 2] = ["rails-schema", "rails-routes"];

/// Whether the Ruby check, rather than the check of the programs a built-in runs, finds `extractor`'s `program`: a
/// bridged built-in's Ruby, found outside the checkout and checked for its version ([`need`]). Any other extractor's
/// `ruby` (a `command-output` command's) is a program like any other.
pub(crate) fn checks_its_own_ruby(extractor: &str, program: &str) -> bool {
    BRIDGED.contains(&extractor) && program == ruby_program::LAUNCHER
}

/// Why the Ruby `definition`'s built-in runs its program with (the project at `project`, in the checkout at `root`)
/// can't run it, naming the Ruby to install; `None` when it can, or the built-in runs no Ruby (a snapshot's).
pub(crate) fn need(root: &Path, project: &Path, definition: &Value) -> Option<String> {
    unmet(root, project, definition, std::env::var("PATH").ok().as_deref())
}

/// [`need`], with the search path `path`.
fn unmet(root: &Path, project: &Path, definition: &Value, path: Option<&str>) -> Option<String> {
    let extractor = crate::extractors::builtin(definition).unwrap_or_default();
    let runs_ruby = crate::extractors::programs(definition)
        .iter()
        .any(|program| checks_its_own_ruby(extractor, &program.program));
    if !runs_ruby {
        return None;
    }
    let repositories: Vec<PathBuf> = [root, project]
        .iter()
        .filter_map(|directory| directory.canonicalize().ok())
        .collect();
    let searched = ruby_program::probe_path(path, &repositories);
    let reason = ruby_program::ready(path, &repositories, |ruby| probe(ruby, &searched)).err()?;
    let (major, minor) = ruby_program::MINIMUM_RUBY;
    Some(format!(
        "{extractor} runs its program with the machine's Ruby {major}.{minor} or newer, on PATH outside the repository, but {reason}: install Ruby {major}.{minor} or newer (https://www.ruby-lang.org/en/downloads/) on PATH, outside the repository"
    ))
}

/// What `ruby` prints for the bridge's version probe, run away from any checkout with only `path`, the search path's
/// directories outside the repository ([`ruby_program::probe_path`]), and Windows' system directory; `None` when it
/// doesn't run.
fn probe(ruby: &Path, path: &str) -> Option<String> {
    super::lookup::asked(
        crate::runtime::launch(ruby, "ask Ruby its version")
            .args(ruby_program::VERSION_PROBE)
            .current_dir(std::env::temp_dir())
            .env_clear()
            .env("PATH", path)
            .envs(std::env::var_os("SystemRoot").map(|root| ("SystemRoot", root))),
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

    // A version manager's `ruby` runs its tool by name: asked its version, it finds the tool outside the checkout,
    // never the one the checkout holds earlier on PATH.
    #[cfg(unix)]
    #[test]
    fn a_version_managers_ruby_is_asked_its_version_without_what_the_checkout_holds() {
        use std::os::unix::fs::PermissionsExt;
        let script = |file: &std::path::Path, body: &str| {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
        };
        let (checkout, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let marker = machine.path().join("planted-tool-ran");
        script(
            &checkout.path().join("bin/rubyshim-tool"),
            &format!("echo ran > '{}'\nexit 1", marker.display()),
        );
        script(&machine.path().join("shims/ruby"), "exec rubyshim-tool \"$@\"");
        script(&machine.path().join("tools/rubyshim-tool"), "printf 3.4");
        let path = std::env::join_paths([
            checkout.path().join("bin"),
            machine.path().join("shims"),
            machine.path().join("tools"),
        ])
        .unwrap()
        .into_string()
        .unwrap();
        let definition = json!({"id": "db", "extractor": "rails-schema", "renderer": "database", "inputs": {}});
        assert_eq!(super::unmet(checkout.path(), checkout.path(), &definition, Some(&path)), None);
        assert!(!marker.exists(), "the checkout's tool ran");
    }

    // A `ruby` in another checkout of the repository, a linked worktree or the main checkout, is the repository's too:
    // doctor passes it over as the bridge does, though only the checkout examined is named.
    #[cfg(unix)]
    #[test]
    fn a_ruby_in_another_checkout_of_the_repository_is_never_ready() {
        use std::os::unix::fs::PermissionsExt;
        let git = |directory: &std::path::Path, arguments: &[&str]| {
            let output = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(arguments)
                .current_dir(directory)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
        };
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let (main, linked) = (base.join("main"), base.join("linked"));
        fs::create_dir_all(&main).unwrap();
        fs::write(main.join("notes.txt"), "notes\n").unwrap();
        git(&main, &["init", "-q"]);
        git(&main, &["add", "-A"]);
        git(&main, &["commit", "-qm", "one"]);
        git(&main, &["worktree", "add", "-q", &linked.to_string_lossy()]);
        for checkout in [&main, &linked] {
            let ruby = checkout.join("bin").join("ruby");
            fs::create_dir_all(ruby.parent().unwrap()).unwrap();
            fs::write(&ruby, "#!/bin/sh\nprintf '3.4'\n").unwrap();
            fs::set_permissions(&ruby, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let definition = json!({"id": "db", "extractor": "rails-schema", "renderer": "database", "inputs": {}});
        // The linked worktree examined: the main checkout's `ruby` is the repository's.
        let path = main.join("bin").to_string_lossy().into_owned();
        let need = super::unmet(&linked, &linked, &definition, Some(&path)).unwrap();
        assert!(need.contains("only inside the repository"), "{need}");
        // The main checkout examined: the linked worktree's is too.
        let path = linked.join("bin").to_string_lossy().into_owned();
        let need = super::unmet(&main, &main, &definition, Some(&path)).unwrap();
        assert!(need.contains("only inside the repository"), "{need}");
        // A machine's Ruby beside it is ready.
        let machine = ruby("3.4");
        let path = std::env::join_paths([linked.join("bin"), machine.path().to_path_buf()]).unwrap();
        assert_eq!(super::unmet(&main, &main, &definition, path.to_str()), None);
    }

    #[test]
    fn a_built_in_that_runs_no_ruby_needs_none() {
        let checkout = tempfile::tempdir().unwrap();
        let snapshot = json!({"id": "db", "extractor": "rails-schema", "renderer": "database", "inputs": {"snapshot": "db.json"}});
        assert_eq!(super::unmet(checkout.path(), checkout.path(), &snapshot, None), None);
        let files = json!({"id": "files", "extractor": "repository-map", "renderer": "graph"});
        assert_eq!(super::unmet(checkout.path(), checkout.path(), &files, None), None);
    }

    // Another extractor's `ruby` (a command it runs) is checked as any program is, not as the bridge's Ruby.
    #[cfg(unix)]
    #[test]
    fn another_extractors_ruby_is_a_program_like_any_other() {
        let checkout = tempfile::tempdir().unwrap();
        let command = json!({"id": "out", "extractor": "command-output", "renderer": "graph",
            "inputs": {"commands": [{"command": ["ruby", "tools/report.rb"]}]}});
        let old = ruby("3.2");
        let path = old.path().to_string_lossy().into_owned();
        assert_eq!(super::unmet(checkout.path(), checkout.path(), &command, Some(&path)), None);
        assert!(!super::checks_its_own_ruby("command-output", "ruby"));
        assert!(super::checks_its_own_ruby("rails-schema", "ruby"));
    }
}
