---
description: "laravel-schema's differential corpus: the inputs the Rust library's output was captured over, with what it wrote for each"
---

# laravel-schema's differential corpus

The inputs the Rust `laravel-database` library's output was captured over before
the library moved to PHP, with what it wrote for each. The PHP library's
`CorpusTest` (`packages/extractors/sdk-php/laravel/tests/CorpusTest.php`)
replays every case and compares: the Rust library is gone, so this is how its
byte-identical output stays checked.

- `repositories/`: 486 repositories, each a directory holding a Laravel
  application or what a case reads instead (a schema dump alone, a monorepo, a
  `composer.json` that doesn't require Laravel). One a case shares with others
  is named for the shortest of them.
- `cases.json`: 527 cases, each a repository (`null` for an empty one) and the
  definition's `inputs`.
- `cuts.json`: 38 cases that are a repository with one file cut off part way
  (`"<case>": ["<repository>/<path>", <byte offset>]`). The test makes each.
- `goldens/<case>.json`, or `.txt` for a failure: the Rust library's extraction
  (`serde_json` pretty-printed, as the Rust SDK finished it) or its failure
  with its causes (`{error:#}`); `.warnings`, the warnings it gave, one a line;
  and `.diagnostics`, the lines it logged, when it logged any. Each case also
  ran with a composition of macros (the apply stage made with 15 of them, one
  for each way a macro expands or can't); `<case>.macros.*` are its goldens
  where they differ from the built-in's, which is for 4 cases.

The test compares an extraction as JSON, its entities and relationships in order
of ID (the Engine's order, which the PHP SDK writes), an exact number
(`{"exactNumber": …}`, which only the Rust SDK writes) as the number, and object
keys in any order; it compares the failure, the warnings and the log byte for
byte, the log up to the PHP program's own `error:` line.

The cases are 565 of the 2,038 the move was gated on, which had 0 differences
but for 3 the Rust library panicked on (index out of bounds) and the PHP library
fails, saying the file ends before the body of an `if` (`SchemaTest` pins them).
The rest were trimmed for size: every case that fails is here, with the
fixtures, the input variants, the hand-written migration shapes, a schema dump
of each kind, and a truncation and a mutation of most sources. Most cases whose
extraction is over 60 KB (the whole helpdesk truncated or mutated, namespaced
copies of the shapes) are not, nor the two that combine every shape or the two
whose output names the machine's directory.
The sources are first-party: the built-in's helpdesk fixture and migrations,
schema dumps and shapes written for the corpus, and truncated and mutated
copies of them, drawn with a fixed seed.

## How it was made

The goldens were written by the Rust library at commit
`17ccf80fe6fbf4d7f3af1d03b14a9d41ba6de2b1` (main before the move), with this test
added to `packages/extractors/laravel-schema/tests` and run as
`CORPUS=<build> CORPUS_OUT=<out> cargo test -p projections-extractor-laravel-schema --test zz_capture`,
`<build>` being what `python3 build.py build . <build>` makes of this directory
and the goldens then saved by `python3 build.py goldens <out> .`:

```rust
use projections_extractor_laravel_database::{Macro, Macros, STAGE_APPLY, apply_stage, defaults, extract};
use projections_extractor_laravel_schema::collect;
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::PathBuf;

/// The macros of the corpus's macros composition, one for each way a macro expands or can't.
fn macros() -> Macros {
    let mut macros = Macros::default();
    macros.define(
        "auditColumns",
        Macro::new(|_| {
            Ok("$table->foreignId('created_by')->nullable()->constrained('users');\n$table->foreignId('updated_by')->nullable()->constrained('users');".into())
        }),
    );
    macros.define(
        "money",
        Macro::new(|call| match call.text(0, "name") {
            Some(name) => Ok(format!("$table->decimal('{name}', 12, 2)->unsigned();")),
            None => Err("money takes the column's name".into()),
        }),
    );
    macros.define("broken", Macro::new(|_| Err("broken macro".into())));
    macros.define("unparsable", Macro::new(|_| Ok("$table->string('x".into())));
    macros.define("recursive", Macro::new(|_| Ok("$table->recursive();".into())));
    macros.define(
        "echoArgs",
        Macro::new(|call| {
            let names: Vec<String> = call.names.iter().map(|n| n.clone().unwrap_or_else(|| "-".into())).collect();
            let literals: Vec<String> = call
                .literals
                .iter()
                .map(|l| l.as_ref().map_or_else(|| "?".into(), |l| l.display()))
                .collect();
            Ok(format!(
                "$table->string({}); // {} {} {} {:?} {:?}",
                call.arguments.join(", "),
                call.name,
                names.join(","),
                literals.join(","),
                call.argument(1, "length"),
                call.position(0, "name")
            ))
        }),
    );
    macros.define(
        "sized",
        Macro::new(|call| {
            let name = call.text(0, "name").ok_or("sized needs a name")?;
            let precision = call.text(1, "precision").unwrap_or_else(|| "2".into());
            Ok(format!("$table->decimal('{name}', 10, {precision});"))
        }),
    );
    macros.define(
        "withIf",
        Macro::new(|_| Ok("if (Schema::hasTable('invoices')) { $table->string('if_yes'); } else { $table->string('if_no'); }\nforeach ($a as $b) {}".into())),
    );
    macros.define("dropper", Macro::new(|_| Ok("$table->drop();".into())));
    macros.define("nested", Macro::new(|_| Ok("$table->money('nested_money');\n$table->auditColumns();".into())));
    macros.define("renamer", Macro::new(|_| Ok("$table->rename('renamed_by_macro_2');".into())));
    macros.define("returner", Macro::new(|_| Ok("return;\n$table->string('after');".into())));
    macros.define("looper", Macro::new(|_| Ok("while (true) { $table->string('w'); }".into())));
    macros.define("assigner", Macro::new(|_| Ok("$n = 'assigned_col';\n$table->string($n);\n$table->engine = 'Macro';".into())));
    macros
}

#[test]
fn capture() {
    let (Ok(build), Ok(capture)) = (std::env::var("CORPUS"), std::env::var("CORPUS_OUT")) else { return };
    let (build, capture) = (PathBuf::from(build), PathBuf::from(capture));
    fs::create_dir_all(&capture).unwrap();
    let inputs: Map<String, Value> = serde_json::from_str(&fs::read_to_string(build.join("inputs.json")).unwrap()).unwrap();
    for (name, inputs) in &inputs {
        let root = build.join(name).canonicalize().unwrap();
        let files = repository_files(&root).unwrap();
        for variant in ["", ".macros"] {
            let definition = json!({"id": "subject", "extractor": "laravel-schema", "inputs": inputs});
            let cx = testing::context(&root, definition).with_files(files.clone());
            let extracted = if variant.is_empty() {
                testing::extract(&cx, collect)
            } else {
                testing::extract(&cx, |cx| extract(cx, |options| defaults(options).replace(STAGE_APPLY, apply_stage(macros()))))
            };
            let out = match extracted {
                Ok(extraction) => format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
                Err(error) => format!("{error:#}\n"),
            };
            let warnings: String = cx.warnings().iter().map(|w| format!("{w}\n")).collect();
            fs::write(capture.join(format!("{name}{variant}.out")), out).unwrap();
            fs::write(capture.join(format!("{name}{variant}.warnings")), warnings).unwrap();
            fs::write(capture.join(format!("{name}{variant}.diagnostics")), cx.diagnostics()).unwrap();
        }
    }
}
```

The build script (Python 3) makes each case whole for the capture and saves the
capture's output as goldens:

```python
"""Makes laravel-schema's corpus whole for the capture (`build`), and saves the capture as its goldens (`goldens`)."""
import json, os, shutil, sys


def build(corpus, out):
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    inputs = {}
    for case in json.load(open(os.path.join(corpus, "cases.json")))["cases"]:
        root = os.path.join(out, case["name"])
        if case["repository"] is None:
            os.makedirs(root)
        else:
            shutil.copytree(os.path.join(corpus, "repositories", case["repository"]), root)
        inputs[case["name"]] = case["inputs"]
    for name, (source, offset) in json.load(open(os.path.join(corpus, "cuts.json"))).items():
        repository, path = source.split("/", 1)
        root = os.path.join(out, name)
        shutil.copytree(os.path.join(corpus, "repositories", repository), root)
        with open(os.path.join(root, path), "rb") as f:
            data = f.read()[:offset]
        with open(os.path.join(root, path), "wb") as f:
            f.write(data)
        inputs[name] = {}
    with open(os.path.join(out, "inputs.json"), "w") as f:
        json.dump(inputs, f, ensure_ascii=False)


def goldens(capture, corpus):
    out = os.path.join(corpus, "goldens")
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    names = sorted({f.split(".")[0] for f in os.listdir(capture)})
    for name in names:
        read = lambda variant, part: open(os.path.join(capture, f"{name}{variant}.{part}"), encoding="utf-8", newline="").read()
        parts = lambda variant: [read(variant, part) for part in ("out", "warnings", "diagnostics")]
        for variant in ("", ".macros"):
            if variant and parts(variant) == parts(""):
                continue
            text, warnings, diagnostics = parts(variant)
            kind = "json" if text.startswith("{") else "txt"
            files = {kind: text, "warnings": warnings, "diagnostics": diagnostics}
            for suffix, content in files.items():
                if content or suffix == "warnings":
                    with open(os.path.join(out, f"{name}{variant}.{suffix}"), "w", encoding="utf-8", newline="") as f:
                        f.write(content)


if __name__ == "__main__":
    {"build": build, "goldens": goldens}[sys.argv[1]](sys.argv[2], sys.argv[3])
```
