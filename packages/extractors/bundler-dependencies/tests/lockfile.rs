//! `rails-app/v1` and `v2` are one Rails application's `Gemfile.lock` a release
//! apart, each read by Bundler's own `Bundler::LockfileParser`: Rails moves from
//! 7.1.3.4 to 7.1.4, Devise (from Git) to a newer commit, bootsnap leaves,
//! solid_queue arrives with the gems it needs, and the application is locked
//! for aarch64-linux as well. Regenerate the golden extraction with
//! `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-bundler-dependencies`.

use projections_extractor_bundler_dependencies::collect;
use projections_extractor_sdk::testing::{self, golden};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Summaries, repository_files};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// The committed fixtures.
fn committed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A copy of the fixtures with each `*.fixture` file under its real name. They are committed as `*.fixture` because
/// GitHub's dependency graph would otherwise read their old pins, and the advisories since published for them, as this
/// repository's own dependencies.
fn fixtures() -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            if entry.file_type().unwrap().is_dir() {
                fs::create_dir_all(to.join(&name)).unwrap();
                copy(&entry.path(), &to.join(&name));
            } else {
                fs::copy(entry.path(), to.join(name.strip_suffix(".fixture").unwrap_or(&name))).unwrap();
            }
        }
    }
    let copied = tempfile::tempdir().unwrap();
    copy(&committed(), copied.path());
    copied
}

fn context(root: &Path, inputs: Value) -> Context {
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "gems", "extractor": "bundler-dependencies", "inputs": inputs});
    testing::context(root, definition).with_files(files)
}

fn extract(lockfile: &str) -> Value {
    let fixtures = fixtures();
    testing::extract(&context(fixtures.path(), json!({"lockfile": lockfile})), collect).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no entity {id}"))
}

fn edge<'a>(extraction: &'a Value, from: &str, to: &str) -> Option<&'a Value> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|relationship| relationship["from"] == from && relationship["to"] == to)
}

#[test]
fn reads_a_rails_lockfile_into_the_dependency_graph() {
    let extraction = extract("rails-app/v2/Gemfile.lock");
    golden(&committed().join("rails-app.expected.json"), &extraction);
    let root = entity(&extraction, "project-root");
    assert_eq!(root["label"], "Gemfile");
    assert_eq!(
        root["data"],
        json!({"path": "rails-app/v2", "platforms": ["aarch64-linux", "arm64-darwin", "x86_64-linux"], "ruby": "3.3.4p94", "bundler": "2.5.18"})
    );
    // DEPENDENCIES are the project's direct dependencies, with the requirement the Gemfile declares.
    let rails = edge(&extraction, "project-root", "package:rails").unwrap();
    assert_eq!(rails["data"], json!({"version": "~> 7.1.4"}));
    assert_eq!(rails["label"], "~> 7.1.4");
    assert!(edge(&extraction, "project-root", "package:actionpack").is_none());
    // Each gem's own dependencies, with the requirement it names them with.
    let actionpack = edge(&extraction, "package:rails", "package:actionpack").unwrap();
    assert_eq!(actionpack["data"]["version"], "= 7.1.4");
    // A gem locked for three platforms is one package with its version, the platforms only on the project.
    assert_eq!(
        entity(&extraction, "package:nokogiri")["data"],
        json!({"version": "1.16.7", "source": "https://rubygems.org/"})
    );
    // Declared, but locked for no platform this lockfile has: shown with its requirement and no version.
    assert_eq!(entity(&extraction, "package:tzinfo-data")["data"], json!({}));
    assert!(edge(&extraction, "project-root", "package:tzinfo-data").is_some());
    assert_eq!(extraction["metadata"]["unresolved"], json!([["project-root", "tzinfo-data"]]));
    // Rails depends on Bundler, which no lockfile locks: not unresolved and not drawn.
    assert!(edge(&extraction, "package:rails", "package:bundler").is_none());
    let ids: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted);
}

#[test]
fn git_and_path_sources_keep_their_revision_and_the_path_gem_is_the_projects_own() {
    let extraction = extract("rails-app/v2/Gemfile.lock");
    assert_eq!(
        entity(&extraction, "package:devise")["data"],
        json!({"version": "4.9.4", "source": "git+https://github.com/heartcombo/devise.git", "revision": "9f0c3a1e5d7b2c4a6e8f0b1d3c5e7a9b2d4f6a8c", "branch": "main"})
    );
    let billing = entity(&extraction, "package:billing");
    assert_eq!(
        billing["data"],
        json!({"version": "0.1.0", "source": "engines/billing", "workspaceMember": true})
    );
    assert!(edge(&extraction, "project-root", "package:billing").is_some());
    assert_eq!(
        edge(&extraction, "package:billing", "package:money").unwrap()["data"]["version"],
        "~> 6.19"
    );
}

#[test]
fn an_upgrade_is_one_modified_package_whose_version_changes() {
    let before = extract("rails-app/v1/Gemfile.lock");
    let after = extract("rails-app/v2/Gemfile.lock");
    // The ID leaves the version out, so the same package carries both versions.
    assert_eq!(entity(&before, "package:rails")["data"]["version"], "7.1.3.4");
    assert_eq!(entity(&after, "package:rails")["data"]["version"], "7.1.4");
    assert_eq!(entity(&before, "package:puma")["data"]["version"], "6.4.2");
    assert_eq!(entity(&after, "package:puma")["data"]["version"], "6.4.3");
    // A Git gem whose version stays the same still changes: its revision moved.
    assert_ne!(
        entity(&before, "package:devise")["data"]["revision"],
        entity(&after, "package:devise")["data"]["revision"]
    );
    // The declared requirement changes on the project's relationship.
    assert_eq!(
        edge(&before, "project-root", "package:rails").unwrap()["data"]["version"],
        "~> 7.1.3, >= 7.1.3.4"
    );
    let ids = |extraction: &Value| -> Vec<String> {
        extraction["entities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let (before_ids, after_ids) = (ids(&before), ids(&after));
    assert!(before_ids.contains(&"package:bootsnap".to_owned()) && !after_ids.contains(&"package:bootsnap".to_owned()));
    assert!(after_ids.contains(&"package:solid_queue".to_owned()) && !before_ids.contains(&"package:solid_queue".to_owned()));
    // fugit arrives with solid_queue, not as a declared dependency.
    assert!(edge(&after, "package:solid_queue", "package:fugit").is_some());
    assert!(edge(&after, "project-root", "package:fugit").is_none());
}

#[test]
fn a_gem_library_locks_its_own_gemspec_and_its_development_dependencies() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join("gems.locked"),
        "PATH\n  remote: .\n  specs:\n    ledger (2.0.0)\n      bigdecimal (~> 3.1)\n\nGEM\n  remote: https://rubygems.org/\n  specs:\n    bigdecimal (3.1.8)\n    minitest (5.24.0)\n    stray (1.0.0)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  ledger!\n  minitest (~> 5.0)\n\nBUNDLED WITH\n   2.5.18\n",
    )
    .unwrap();
    let extraction = testing::extract(&context(root, json!({})), collect).unwrap();
    assert_eq!(entity(&extraction, "project-root")["label"], "gems.rb");
    assert_eq!(entity(&extraction, "package:ledger")["data"]["workspaceMember"], true);
    assert!(edge(&extraction, "package:ledger", "package:bigdecimal").is_some());
    assert!(edge(&extraction, "project-root", "package:minitest").is_some());
    // Locked, but reached from nothing declared: kept under the project, marked indirect.
    assert_eq!(
        edge(&extraction, "project-root", "package:stray").unwrap()["data"],
        json!({"indirect": true})
    );
}

#[test]
fn a_revision_without_the_lockfile_is_absent() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("Gemfile"), "source \"https://rubygems.org\"\n").unwrap();
    let cx = context(root, json!({}));
    let extraction = testing::extract(&cx, collect).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["Gemfile.lock"]));
    assert_eq!(extraction["entities"], json!([]));
}

#[test]
fn a_gem_without_a_lockfile_is_what_its_gemspec_declares() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(
        root.join("ledger.gemspec"),
        "require_relative \"lib/ledger/version\"\n\nGem::Specification.new do |s|\n  s.name = \"ledger\"\n  s.version = Ledger::VERSION\n  s.required_ruby_version = \">= 3.2.0\"\n  s.add_dependency \"bigdecimal\", \"~> 3.1\"\n  s.add_dependency \"logger\"\n  s.add_development_dependency \"minitest\", \">= 5.0\", \"< 6\"\n  s.add_dependency \"json\", JSON_REQUIREMENT\nend\n",
    )
    .unwrap();
    fs::write(root.join("Gemfile"), "source \"https://rubygems.org\"\ngemspec\n").unwrap();
    let extraction = testing::extract(&context(root, json!({})), collect).unwrap();
    assert_eq!(extraction["presence"], "present");
    assert!(extraction.get("missingInputs").is_none(), "{extraction}");
    let project = entity(&extraction, "project-root");
    assert_eq!(project["label"], "ledger.gemspec");
    assert_eq!(
        project["data"],
        json!({"path": ".", "gemspec": "ledger.gemspec", "name": "ledger", "ruby": ">= 3.2.0"})
    );
    // Each declared gem, with its requirement and no version.
    let bigdecimal = edge(&extraction, "project-root", "package:bigdecimal").unwrap();
    assert_eq!(
        (&bigdecimal["kind"], &bigdecimal["label"]),
        (&json!("depends-on"), &json!("~> 3.1"))
    );
    assert_eq!(entity(&extraction, "package:bigdecimal")["data"], json!({}));
    assert_eq!(edge(&extraction, "project-root", "package:logger").unwrap()["data"], json!({}));
    let minitest = edge(&extraction, "project-root", "package:minitest").unwrap();
    assert_eq!(
        (&minitest["kind"], &minitest["data"]["version"]),
        (&json!("devDependencies"), &json!(">= 5.0, < 6"))
    );
    // A computed requirement is listed, not guessed.
    assert!(edge(&extraction, "project-root", "package:json").is_none());
    assert_eq!(
        extraction["metadata"]["unresolved"],
        json!(["ledger.gemspec:10: s.add_dependency \"json\", JSON_REQUIREMENT"])
    );

    // Once the gem tracks its lockfile, the lockfile is read, as before.
    fs::write(
        root.join("Gemfile.lock"),
        "PATH\n  remote: .\n  specs:\n    ledger (2.0.0)\n      bigdecimal (~> 3.1)\n\nGEM\n  remote: https://rubygems.org/\n  specs:\n    bigdecimal (3.1.8)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  ledger!\n\nBUNDLED WITH\n   2.5.18\n",
    )
    .unwrap();
    let locked = testing::extract(&context(root, json!({})), collect).unwrap();
    assert_eq!(entity(&locked, "project-root")["label"], "Gemfile");
    assert_eq!(entity(&locked, "package:bigdecimal")["data"]["version"], "3.1.8");
}

#[test]
fn a_named_gemspec_reads_its_own_directory_and_several_need_a_name() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::create_dir_all(root.join("examples/ext")).unwrap();
    fs::write(
        root.join("examples/ext/ext.gemspec"),
        "Gem::Specification.new do |s|\n  s.add_dependency %q<rack>, [\">= 3\"]\nend\n",
    )
    .unwrap();
    fs::write(root.join("a.gemspec"), "Gem::Specification.new do |s|\nend\n").unwrap();
    fs::write(root.join("b.gemspec"), "Gem::Specification.new do |s|\nend\n").unwrap();
    let named = testing::extract(&context(root, json!({"gemspec": "examples/ext/ext.gemspec"})), collect).unwrap();
    assert_eq!(entity(&named, "project-root")["data"]["path"], "examples/ext");
    assert_eq!(edge(&named, "project-root", "package:rack").unwrap()["label"], ">= 3");
    let failed = Failed::summarized(&testing::extract(&context(root, json!({})), collect).unwrap_err(), Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "The lockfile isn't tracked and several gemspecs are beside it: name one with inputs.gemspec"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new(
            "Gemfile.lock isn't tracked and 2 gemspecs are beside it (a.gemspec, b.gemspec)"
        ))
    );
}

#[test]
fn a_lockfile_that_isnt_utf8_says_what_to_do() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("Gemfile"), "source \"https://rubygems.org\"\n").unwrap();
    fs::write(
        root.join("Gemfile.lock"),
        b"GEM\n  remote: https://rubygems.org/\n  specs:\n    caf\xe9 (1.0)\n",
    )
    .unwrap();
    let failed = Failed::summarized(&testing::extract(&context(root, json!({})), collect).unwrap_err(), Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "The lockfile can't be read: save it as UTF-8, at most 32 MiB, or run bundle install to rewrite it"
    );
    assert_eq!(failed.first.and_then(|first| first.path).as_deref(), Some("Gemfile.lock"));
}
