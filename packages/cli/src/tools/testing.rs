//! The `test` tool: projections' tests by kind, as `projections test` runs them.

use serde_json::Value;

use super::{
    Answer, Failure,
    checks::{options, run, strings},
};
use crate::service::Service;

/// `test`: the kinds of test asked for (every one by default), as `projections test` runs them, with the renderer checks
/// in a headless browser unless `browser: false`.
pub(super) async fn test(service: &Service, input: &Value) -> Answer {
    use crate::check::Kind;
    let ci = crate::runtime::in_ci();
    // A CI job tests the commit it checked out in place, with what it built, as `projections test` does there.
    let mut runner = service.runner().without_trials();
    if ci {
        runner = runner.with_in_place(true);
    }
    let mut kinds = Vec::new();
    for name in strings(input, "kinds") {
        let Some(kind) = Kind::ALL.into_iter().find(|kind| kind.name() == name) else {
            return Err(Failure(format!(
                "No kind of test {name}: the kinds are comparators, rules, extractors and renderers"
            )));
        };
        kinds.push(kind);
    }
    let browser = input["browser"] != false;
    let runs = |kind: Kind| kinds.is_empty() || kinds.contains(&kind);
    let renders = runs(Kind::Renderers);
    // An option only one kind reads, given with a run that leaves that kind out, says so rather than doing nothing.
    for (given, option, kind) in [
        (input["coverage"] == true, "coverage", Kind::Comparators),
        (input.get("browser").is_some(), "browser", Kind::Renderers),
    ] {
        if given && !runs(kind) {
            return Err(Failure(format!(
                "{option} belongs to the {} tests, which this run leaves out: add {} to kinds",
                kind.name(),
                kind.name()
            )));
        }
    }
    let narrows = !(strings(input, "scenarios").is_empty() && strings(input, "checks").is_empty());
    if narrows && !(renders && browser) {
        return Err(Failure::from(
            "scenarios and checks narrow the renderer checks, which run only with the renderers kind and a browser",
        ));
    }
    let mode = crate::check::Mode::Test(crate::check::Test { kinds, ci });
    run(&runner, options(&runner, input, mode, renders && browser)).await
}
