//! The factories work as their inputs do: a stage made by hand reads what the definition's inputs would have it read,
//! and rejects what they reject.

use projections_extractor_bundler::{Options, Pipeline, defaults, extract, files, graph, options, read};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const LOCKFILE: &str = "GEM\n  remote: https://rubygems.org/\n  specs:\n    rake (13.0.6)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  rake\n\nBUNDLED WITH\n   2.4.10\n";

fn run(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "gems", "extractor": "bundler-dependencies", "inputs": {}});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn by_hand(gemspec: Option<&str>, lockfile: Option<&str>) -> Pipeline {
    Pipeline::from(vec![
        files(gemspec.map(str::to_owned), lockfile.map(str::to_owned)),
        read(),
        graph(),
    ])
}

#[test]
fn the_files_stage_normalizes_its_lockfile_as_inputs_lockfile_is() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir_all(directory.path().join("app")).unwrap();
    fs::write(directory.path().join("app/Gemfile.lock"), LOCKFILE).unwrap();
    let options = Options {
        gemspec: None,
        lockfile: Some("app/Gemfile.lock".into()),
    };
    let built_in = run(directory.path(), defaults(&options)).unwrap();
    assert!(built_in.to_string().contains("rake"), "{built_in}");
    for lockfile in ["./app/Gemfile.lock", "app/./Gemfile.lock", "app/Gemfile.lock"] {
        assert_eq!(
            run(directory.path(), by_hand(None, Some(lockfile))).unwrap(),
            built_in,
            "{lockfile}"
        );
    }
}

#[test]
fn the_files_stage_rejects_what_the_inputs_reject() {
    let directory = tempfile::tempdir().unwrap();
    for (gemspec, lockfile, inputs) in [
        (Some(""), None, json!({"gemspec": ""})),
        (Some("../x.gemspec"), None, json!({"gemspec": "../x.gemspec"})),
        (None, Some(" "), json!({"lockfile": " "})),
        (None, Some("../x.lock"), json!({"lockfile": "../x.lock"})),
        (Some("a.gemspec"), Some(""), json!({"gemspec": "a.gemspec", "lockfile": ""})),
        // A declared path separates its folders with `/` alone, on every system.
        (Some("my\\gem.gemspec"), None, json!({"gemspec": "my\\gem.gemspec"})),
        (None, Some("app\\Gemfile.lock"), json!({"lockfile": "app\\Gemfile.lock"})),
    ] {
        let failure = run(directory.path(), by_hand(gemspec, lockfile)).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

/// A gemspec found beside an untracked lockfile is one the revision lists, not a declared path: where the system allows
/// a `\` in a file's name, it is still the subject.
#[cfg(unix)]
#[test]
fn a_listed_gemspec_with_a_backslash_in_its_name_is_the_subject() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("my\\gem.gemspec"),
        "Gem::Specification.new do |spec|\n  spec.name = \"mygem\"\n  spec.add_dependency \"rake\"\nend\n",
    )
    .unwrap();
    let options = Options {
        gemspec: None,
        lockfile: None,
    };
    let extraction = run(directory.path(), defaults(&options)).unwrap();
    assert_eq!(extraction["presence"], "present", "{extraction}");
    assert!(extraction.to_string().contains("rake"), "{extraction}");
}
