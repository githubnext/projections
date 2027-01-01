//! How long a script's stage takes over a large repository's files: each method finds a file at once.

use super::*;
use crate::{Lines, Statistics};
use projections_extractor_sdk::testing;
use std::time::{Duration, Instant};

/// The files of a large repository.
const FILE_COUNT: usize = 50_000;

/// The most that changing each of [`FILE_COUNT`] files may add to reading them.
const MAX_ADDED: Duration = Duration::from_secs(3);

/// The time a stage that does `body` with each counted file (`file`, the `n`th) takes over [`FILE_COUNT`] files, and
/// the statistics it leaves.
fn timed(body: &str) -> (Duration, Vec<Counted>) {
    let root = tempfile::tempdir().unwrap();
    let cx = testing::context(root.path(), json!({"id": "statistics", "extractor": "code-statistics"}));
    let mut statistics = Statistics::new(&cx);
    for n in 0..FILE_COUNT {
        let path = format!("src/f{n:05}.rs");
        statistics.files.push(File {
            path: path.clone(),
            language: crate::LanguageType::Rust,
            test: false,
        });
        statistics.counted.push(Counted {
            path,
            language: "Rust".to_owned(),
            test: false,
            lines: Lines {
                code: 1,
                comment: 0,
                blank: 0,
            },
            bytes: 10,
        });
    }
    let script = Script {
        path: "extract.star".to_owned(),
        source: format!(
            "load('@projections/code-counts', 'counts')\nload('@projections/sdk/extractor', 'stage')\n\ndef pipeline(options, inputs):\n    return counts.defaults(options).after(counts.COUNTS, stage('acme/each', each))\n\ndef each(context):\n    for n, file in enumerate(context.counted()):\n        {body}\n"
        ),
    };
    let (stages, runtime) = compose(&script, &BINDING, &json!({}), &json!({})).unwrap();
    let each = stages.into_iter().find(|stage| stage.name() == "acme/each").unwrap();
    let mut ran = Ran::default();
    ran.0[Window::Files as usize] = true;
    ran.0[Window::Counted as usize] = true;
    let stage = made(each, &runtime, Window::Counted, ran).unwrap();
    let started = Instant::now();
    stage.run(&mut statistics).unwrap();
    (started.elapsed(), statistics.counted)
}

#[test]
fn a_convention_over_every_file_of_a_large_repository_takes_time_in_proportion_to_it() {
    let (read, _) = timed("pass");
    let (changing, counted) = timed(
        "context.classify(file['path'], test = True)\n        context.group(file['path'], 'Generated')\n        if n % 2:\n            context.remove(file['path'])",
    );
    assert_eq!(counted.len(), FILE_COUNT / 2);
    assert!(counted.iter().all(|counted| counted.test && counted.language == "Generated"));
    // Classifying, grouping and leaving out every file adds about half a second to reading them in a debug build; if each
    // scanned the files again, it would be billions of comparisons, tens of seconds. The bound leaves room for a slow
    // runner.
    let added = changing.saturating_sub(read);
    assert!(added < MAX_ADDED, "{added:?} more than reading, {read:?}");
}
