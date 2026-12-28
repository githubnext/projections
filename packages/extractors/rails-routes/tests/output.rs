//! rails-routes' output, pinned: the extraction (or failure) and the diagnostics it writes for each case of
//! `tests/fixtures/goldens.json`, byte for byte, so a change to how it is built can prove its output unchanged. The
//! cases and their goldens are a differential corpus: `tests/fixtures/README.md` says where they came from.

use projections_extractor_rails_routes::collect;
use projections_extractor_rails_routing::{Dsl, Method, Options, STAGE_EVALUATE, Stmt, defaults, evaluate_stage, extract};
use projections_extractor_sdk::{Diagnostic, Failed, Summaries, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Copies the directory `from` to `to`.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// The routing helpers of the corpus' extension cases (`"dsl": "helpers"`): a team's own methods of the routing DSL, one
/// for each utility a method uses (`scope_block`, `expand`, `constraints_block`, `unresolved`, `run`, `evaluate`), its
/// options and a removed method. The Ruby library's golden test runs the same helpers, written in Ruby.
fn helpers() -> Dsl {
    let block = |call: &projections_extractor_rails_routing::Call| -> Vec<Stmt> {
        call.block.as_ref().map(|block| block.body.clone()).unwrap_or_default()
    };
    let mut dsl = Dsl::rails();
    // `api_version N do … end`: its routes under `vN`, their path, controller module and name.
    dsl.define(
        "api_version",
        Method::new(move |mapper, expr, call, _| {
            let version = call.positional().next().map(|v| v.text.clone()).unwrap_or_default();
            let options = Options::from_ruby(&format!("path: \"v{version}\", module: \"v{version}\", as: \"v{version}\""))?;
            mapper.scope_block(expr, &options, None, &block(call))
        }),
    );
    // `health_check`: one line of Rails routing.
    dsl.define(
        "health_check",
        Method::new(|mapper, expr, _, _| mapper.expand(expr, r#"get "/up", to: "rails/health#show", as: :rails_health_check"#)),
    );
    // `probes`: several lines, all at the helper's line.
    dsl.define(
        "probes",
        Method::new(|mapper, expr, _, _| {
            mapper.expand(
                expr,
                "namespace :health do\n  get \"live\", to: \"probes#live\"\n  get \"ready\", to: \"probes#ready\"\nend\n",
            )
        }),
    );
    // `versioned :name, version: N`: a resource's index and show under `vN/name`, its version an option (from
    // `with_options` too).
    dsl.define(
        "versioned",
        Method::new(|mapper, expr, call, options| {
            let Some(name) = call.positional().next().and_then(|name| name.name()) else {
                mapper.unresolved(&expr.text, expr.line, "Its resource isn't named");
                return Ok(());
            };
            let version = options
                .get("version")
                .map_or_else(|| "1".to_owned(), |version| version.text.clone());
            mapper.expand(
                expr,
                &format!("resources :{name}, path: \"v{version}/{name}\", only: %i[index show]"),
            )
        }),
    );
    // `restricted CONSTRAINT do … end`: its routes under the constraint object it's given, recorded on their scope.
    dsl.define(
        "restricted",
        Method::new(move |mapper, expr, call, _| mapper.constraints_block(expr, call.positional().next(), &block(call)))
            .computed_arguments(),
    );
    // `legacy "/path"`: routes another application serves, listed with why.
    dsl.define(
        "legacy",
        Method::new(|mapper, expr, _, _| {
            mapper.unresolved(&expr.text, expr.line, "Legacy routes are served by the old application");
            Ok(())
        }),
    );
    // `feature :name do … end`: each call in its block evaluated as the DSL's method of its name, and anything else run.
    dsl.define(
        "feature",
        Method::new(move |mapper, _, call, _| {
            for statement in block(call) {
                match &statement {
                    Stmt::Expr(inner) if inner.call().is_some_and(|call| call.receiver.is_none()) => {
                        mapper.evaluate(inner, inner.call().expect("a call"))?
                    }
                    _ => mapper.run(std::slice::from_ref(&statement))?,
                }
            }
            Ok(())
        }),
    );
    // `twice do … end`: its block, run twice.
    dsl.define(
        "twice",
        Method::new(move |mapper, _, call, _| {
            let body = block(call);
            mapper.run(&body)?;
            mapper.run(&body)
        }),
    );
    // Without `direct`, its calls are unresolved.
    dsl.remove("direct");
    dsl
}

/// Pins what collecting `root` with `inputs` writes, with the built-in or, for `"dsl": "helpers"`, its evaluate stage
/// made with [`helpers`]: the extraction as `<name>.json` (or the failure as `<name>.txt`), and its diagnostics as
/// `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value, dsl: Option<&str>) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let cx = testing::trusted(root, json!({"id": "routes", "extractor": "rails-routes", "inputs": inputs}));
    let result = match dsl {
        None => testing::extract(&cx, collect),
        Some("helpers") => testing::extract(&cx, |cx| {
            extract(cx, |options| defaults(options).replace(STAGE_EVALUATE, evaluate_stage(helpers())))
        }),
        Some(other) => panic!("{name}: no DSL {other}"),
    };
    match result {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

#[test]
fn rails_routes_output_is_pinned() {
    let manifest: Value = serde_json::from_str(&fs::read_to_string(fixtures().join("goldens.json")).unwrap()).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    for case in manifest["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        // A copy, so nothing the extraction might write lands in the fixtures.
        let root = scratch.path().join(name);
        copy(&fixtures().join(case["repository"].as_str().unwrap()), &root);
        check(name, &root, case["inputs"].clone(), case["dsl"].as_str());
    }
}

#[test]
fn a_routes_file_that_doesnt_parse_fails_at_its_line() {
    let directory = tempfile::tempdir().unwrap();
    write(
        directory.path(),
        "config/routes.rb",
        "Rails.application.routes.draw do\n  get \"up\", to: \"health#show\"\n",
    );
    let cx = testing::trusted(directory.path(), json!({"id": "routes", "extractor": "rails-routes", "inputs": {}}));
    let error = testing::extract(&cx, collect).unwrap_err();
    // Its summary is the built-in's own words; the syntax error is its first error, at the block that isn't closed.
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "A routes file doesn't parse as Ruby: fix it, or report it if Ruby runs it"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("this block is never closed").at("config/routes.rb", Some(1)))
    );
}
