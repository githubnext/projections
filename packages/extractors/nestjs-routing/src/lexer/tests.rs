use super::{Kind, tokenize};

fn texts(source: &str) -> Vec<String> {
    tokenize(source).unwrap().into_iter().map(|token| token.text).collect()
}

#[test]
fn comments_strings_templates_and_regexes_are_one_token_or_none() {
    let source = r#"
// @Get(':commented')
/* @Post('block') */
const a = "@Delete(':id')"; const b = '@Put(\'x\')';
const c = `@Patch(${route('@Get(')}) ${`nested ${'@All('}`}`;
const d = /@Get\(['"]/g.test(x) / 2;
"#;
    let tokens = tokenize(source).unwrap();
    assert!(!tokens.iter().any(|token| token.is("@")), "{tokens:?}");
    let template = tokens.iter().find(|token| token.kind == Kind::Template).unwrap();
    assert_eq!(template.value, None);
    let regex = tokens.iter().find(|token| token.kind == Kind::Regex).unwrap();
    assert_eq!(regex.text, r#"/@Get\(['"]/g"#);
    assert!(
        tokens.iter().any(|token| token.is("/")),
        "the division after the call stays a division"
    );
    let string = tokens.iter().find(|token| token.kind == Kind::Str).unwrap();
    assert_eq!(string.value.as_deref(), Some("@Delete(':id')"));
    assert_eq!(tokens.last().unwrap().line, 6);
}

#[test]
fn values_lines_and_spacing_are_recorded() {
    let tokens = tokenize("@Get( `orders/:id` )\n@Header('X-A', \"b\\u0041\")").unwrap();
    assert_eq!(tokens[3].value.as_deref(), Some("orders/:id"));
    assert!(tokens[3].spaced && !tokens[1].spaced);
    let header = tokens.iter().filter(|token| token.kind == Kind::Str).nth(1).unwrap();
    assert_eq!(header.value.as_deref(), Some("bA"));
    assert_eq!(header.line, 2);
}

#[test]
fn operators_and_numbers_are_whole() {
    assert_eq!(
        texts("a?.b ?? c => ...d === 1e-3"),
        ["a", "?.", "b", "??", "c", "=>", "...", "d", "===", "1e-3"]
    );
    assert_eq!(texts("x = a / b / c"), ["x", "=", "a", "/", "b", "/", "c"]);
    assert_eq!(texts("return /a/i"), ["return", "/a/i"]);
    assert_eq!(texts("#!/usr/bin/env node\n#private"), ["#private"]);
}

#[test]
fn what_never_ends_is_an_error_naming_its_line() {
    for (source, message) in [
        ("\n'open", "line 2: a string never ends"),
        ("`open ${a}", "line 1: a template literal never ends"),
        ("`${ open`", "a template literal"),
        ("/* open", "line 1: a comment never ends"),
    ] {
        let error = tokenize(source).unwrap_err().to_string();
        assert!(error.contains(message), "{source}: {error}");
    }
}
