use super::{Piece, Tok, lex};

fn kinds(source: &str, kotlin: bool) -> Vec<Tok> {
    lex(source, "Source", kotlin).unwrap().into_iter().map(|token| token.tok).collect()
}

fn ident(name: &str) -> Tok {
    Tok::Ident(name.to_owned())
}

fn string(text: &str) -> Tok {
    Tok::Str(text.to_owned())
}

#[test]
fn comments_strings_and_characters_hide_what_looks_like_code() {
    let source = "// @Entity\n/* @Table */ a \"@Id \\\"q\\\" \\u0041\\n\" '\\'' '}' b";
    assert_eq!(
        kinds(source, false),
        [ident("a"), string("@Id \"q\" A\n"), Tok::Char, Tok::Char, ident("b")]
    );
    // Java's block comments don't nest; Kotlin's do.
    assert_eq!(kinds("/* /* */ x", false), [ident("x")]);
    assert_eq!(kinds("/* /* */ x */ y", true), [ident("y")]);
}

#[test]
fn text_blocks_drop_their_shared_indentation_and_raw_strings_keep_everything() {
    let java = "x = \"\"\"\n    varchar(20)\n      not null\n    \"\"\";";
    assert_eq!(kinds(java, false)[2], string("varchar(20)\n  not null\n"));
    let kotlin = "x = \"\"\"a \\n ${\"}\"} \"q\"\"\"\"";
    let template = |pieces: &[Piece]| Tok::Template(pieces.to_vec());
    let (text, code) = (|t: &str| Piece::Text(t.to_owned()), |c: &str| Piece::Code(c.to_owned()));
    assert_eq!(kinds(kotlin, true)[2], template(&[text("a \\n "), code("\"}\""), text(" \"q\"")]));
    // A template's braces, strings and characters stay inside the string.
    assert_eq!(
        kinds("\"${map[\"}\"]}x\" y", true),
        [template(&[code("map[\"}\"]"), text("x")]), ident("y")]
    );
    assert_eq!(
        kinds("\"${'{'}$name.x\"", true),
        [template(&[code("'{'"), code("name"), text(".x")])]
    );
    assert_eq!(kinds("\"cost: $ 5\"", true), [string("cost: $ 5")]);
}

#[test]
fn kotlin_labels_and_backticks_are_not_annotations() {
    assert_eq!(kinds("this@Outer.x", true), [ident("this"), Tok::Punct('.'), ident("x")]);
    assert_eq!(kinds("@Entity `when`", true), [Tok::Punct('@'), ident("Entity"), ident("when")]);
}

#[test]
fn numbers_keep_their_suffixes_and_exponents() {
    assert_eq!(
        kinds("1_000L 0x1Fp-3 2.5e+10f .5", false),
        ["1_000L", "0x1Fp-3", "2.5e+10f", ".5"].map(|n| Tok::Num(n.to_owned()))
    );
}

#[test]
fn lines_and_line_breaks_are_tracked() {
    let tokens = lex("a\n/* x\n y */ b \"\"\"\n\n\"\"\" c", "Source", true).unwrap();
    let lines: Vec<(usize, bool)> = tokens.iter().map(|token| (token.line, token.newline)).collect();
    assert_eq!(lines, [(1, true), (3, true), (3, false), (5, false)]);
}

#[test]
fn unclosed_literals_and_comments_fail_with_their_line() {
    for (source, message) in [
        ("x\n\"open", "Source at line 2: unclosed string"),
        ("/* open", "Source at line 1: unclosed comment"),
        ("'ab'", "Source at line 1: unclosed character literal"),
    ] {
        let error = lex(source, "Source", false).unwrap_err().to_string();
        assert!(error.contains(message), "{source:?}: {error}");
    }
}
