//! The editor service on a projection's structural rules (`kind: structural`) and their tests
//! (`kind: structural-tests`): tokens over exactly their CEL, with the variables each expression sees,
//! the diagnostics loading reports, hovers and completions.

use projections_rules_editor::call as edit;
use serde_json::{Value, json};

/// Runs a test on a thread with a large stack: unoptimized builds of the CEL parser use large frames.
fn with_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

fn call(request: Value) -> Value {
    serde_json::from_slice(&edit(&serde_json::to_vec(&request).unwrap())).unwrap()
}

const RULES: &str = r#"format: projections.rules
version: 0
tokens: {estimator: 1}
selectors:
  entities:
    big: {description: Big ones., where: "item.data.size > 10"}
tables:
  owners:
    description: Who owns what.
    key: id
    columns: [team]
    rows:
      - {key: 'a*', team: [core]}
rules:
  - id: owned
    description: Every package has an owner.
    enforcement: required
    must:
      select: {kind: package}
      expression: tables.owners.row(item).hasValue() && tokens(item.label) < 100
      message: prose.code(item.id) + ' has no owner'
  - id: no-legacy
    description: Nothing depends on legacy.
    enforcement: advisory
    never:
      select: {to: {name: legacy}}
      reach: direct
      message: prose.code(from.label) + ' depends on ' + prose.code(to.label)
"#;

/// Tokens as `(line, text, type)`, each token's text read from the source at its position.
fn tokens(source: &str) -> Vec<(usize, String, String)> {
    let lines: Vec<&str> = source.lines().collect();
    call(json!({"op": "tokens", "source": source, "kind": "structural"}))["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|token| {
            let line = token["line"].as_u64().unwrap() as usize;
            let column = token["column"].as_u64().unwrap() as usize;
            let length = token["length"].as_u64().unwrap() as usize;
            let text: String = lines[line - 1].chars().skip(column - 1).take(length).collect();
            (line, text, token["type"].as_str().unwrap().to_owned())
        })
        .collect()
}

/// The 1-based position of `text` on `line`, plus `offset` characters.
fn at(source: &str, line: usize, text: &str, offset: usize) -> (usize, usize) {
    let written = source.lines().nth(line - 1).unwrap();
    let found = written.find(text).unwrap_or_else(|| panic!("{text} on {line}"));
    (line, written[..found].chars().count() + 1 + offset)
}

fn labels(source: &str, (line, column): (usize, usize)) -> Vec<String> {
    call(json!({"op": "complete", "source": source, "kind": "structural", "line": line, "column": column}))["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_structural_rules_files_cel_is_highlighted_with_the_variables_each_expression_sees() {
    with_stack(|| {
        let found = tokens(RULES);
        let kind = |line: usize, text: &str| {
            found
                .iter()
                .find(|(at, spelled, _)| *at == line && spelled == text)
                .map(|(.., ty)| ty.clone())
                .unwrap_or_else(|| panic!("no `{text}` on line {line}: {found:#?}"))
        };
        // A selector's `where`, a rule's expression and message, and a `never` message's ends.
        assert_eq!(kind(6, "item"), "parameter");
        assert_eq!(kind(20, "item"), "parameter");
        assert_eq!(kind(20, "tokens"), "function");
        assert_eq!(kind(21, "prose"), "namespace");
        assert_eq!(kind(28, "from"), "parameter");
        // Prose and keys are the YAML grammar's.
        assert!(!found.iter().any(|(line, ..)| *line == 25), "{found:#?}");
        // A rule whose selector is wrong while it's written still has its expression highlighted.
        let unfinished = tokens(&RULES.replace("select: {kind: package}\n      expression", "select: not-yet\n      expression"));
        assert!(
            unfinished.iter().any(|(line, text, _)| *line == 20 && text == "tables"),
            "{unfinished:#?}"
        );
    });
}

#[test]
fn diagnostics_are_what_loading_reports_and_tests_are_checked_against_their_rules() {
    with_stack(|| {
        let diagnostics = |source: &str, kind: &str, rules: Option<&str>| {
            let mut request = json!({"op": "diagnostics", "source": source, "kind": kind});
            if let Some(rules) = rules {
                request["rules"] = json!(rules);
            }
            call(request)["diagnostics"].as_array().unwrap().clone()
        };
        assert_eq!(diagnostics(RULES, "structural", None), Vec::<Value>::new());
        let unknown = RULES.replace("prose.code(item.id) + ' has no owner'", "nope.id");
        let found = diagnostics(&unknown, "structural", None);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0]["line"], 21);
        assert!(found[0]["message"].as_str().unwrap().contains("nope"), "{found:#?}");
        let invalid = diagnostics("format: projections.rules\nversion: 0\nrules: nope\n", "structural", None);
        assert_eq!(invalid[0]["line"], 3, "{invalid:#?}");
        // A tests file naming a rule its rules file doesn't have is wrong where it names it.
        let tests = "format: projections.rule-tests\nversion: 0\ncases:\n  - name: one\n    extraction: {protocolVersion: 0, schema: graph/v0, entities: [], relationships: []}\n    expect:\n      missing: {outcome: pass}\n";
        let found = diagnostics(tests, "structural-tests", Some(RULES));
        assert!(
            found
                .iter()
                .any(|item| item["line"] == 7 && item["message"].as_str().unwrap().contains("missing")),
            "{found:#?}"
        );
        // Without its rules, everything but the rules its cases name is checked.
        assert_eq!(diagnostics(tests, "structural-tests", None), Vec::<Value>::new());
        assert_eq!(diagnostics("cases: [", "structural-tests", None).len(), 1);
        let shapeless = diagnostics(
            "format: projections.rule-tests\nversion: 0\ncases: nope\n",
            "structural-tests",
            None,
        );
        assert_eq!(shapeless[0]["line"], 3, "{shapeless:#?}");
    });
}

#[test]
fn hovers_and_completions_know_the_variables_functions_and_tables() {
    with_stack(|| {
        let hover = |position: (usize, usize)| {
            call(json!({"op": "hover", "source": RULES, "kind": "structural", "line": position.0, "column": position.1}))["hover"]
                ["markdown"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        assert!(hover(at(RULES, 20, "tokens", 1)).starts_with("```\ntokens(text: string, family: string) -> int\n```"));
        assert!(hover(at(RULES, 20, "item", 1)).contains("item: Entity"));
        assert!(hover(at(RULES, 28, "from", 1)).contains("The relationship's source entity."));
        assert!(
            hover(at(RULES, 20, "tables", 1)).contains("`owners`"),
            "{}",
            hover(at(RULES, 20, "tables", 1))
        );
        // A bare name: the expression's variables and functions, the `prose` and `tables` namespaces, never the
        // comparator language's inputs or library.
        let source = RULES.replace("prose.code(item.id) + ' has no owner'", "it");
        let bare = labels(&source, at(&source, 21, "it", 2));
        for expected in ["item", "entity", "tokens", "prose", "tables", "size"] {
            assert!(bare.contains(&expected.to_owned()), "{expected}: {bare:?}");
        }
        for unexpected in ["before", "graph", "json", "match"] {
            assert!(!bare.contains(&unexpected.to_owned()), "{unexpected}: {bare:?}");
        }
        // A namespace offers only what the checker accepts: CEL's `lists.range`, never the comparator's `lists.zip`.
        let source = RULES.replace("prose.code(item.id) + ' has no owner'", "lists.");
        assert_eq!(labels(&source, at(&source, 21, "lists.", 6)), ["range"]);
        // `tables` shadowed by a comprehension variable is a value, not the namespace.
        let source = RULES.replace("prose.code(item.id) + ' has no owner'", "[item].map(tables, tables.label.)");
        let shadowed = labels(&source, at(&source, 21, "label.", 6));
        assert!(!shadowed.contains(&"row".to_owned()), "{shadowed:?}");
        // After `tables.`, the file's tables; after `item.`, an entity's fields.
        let source = RULES.replace("prose.code(item.id) + ' has no owner'", "tables.");
        assert_eq!(labels(&source, at(&source, 21, "tables.", 7)), ["owners"]);
        let source = RULES.replace("prose.code(item.id) + ' has no owner'", "item.");
        let fields = labels(&source, at(&source, 21, "item.", 5));
        for field in ["id", "kind", "label", "data"] {
            assert!(fields.contains(&field.to_owned()), "{field}: {fields:?}");
        }
    });
}
