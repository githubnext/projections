use super::{Tok, tokens};

fn toks(text: &str) -> Vec<Tok> {
    tokens(text, "t.ex").unwrap().into_iter().map(|t| t.tok).collect()
}

#[test]
fn reads_keys_atoms_sigils_and_heredocs() {
    assert_eq!(
        toks("get \"/\", Page, :home, as: :root # c\n"),
        vec![
            Tok::Ident("get".into()),
            Tok::Str {
                value: "/".into(),
                interpolated: false
            },
            Tok::Punct(","),
            Tok::Alias("Page".into()),
            Tok::Punct(","),
            Tok::Atom("home".into()),
            Tok::Punct(","),
            Tok::Key("as".into()),
            Tok::Atom("root".into()),
            Tok::Newline,
            Tok::Eof
        ]
    );
    assert_eq!(
        toks("~w(a b)a"),
        vec![
            Tok::Sigil {
                letter: "w".into(),
                content: "a b".into(),
                modifiers: "a".into()
            },
            Tok::Eof
        ]
    );
    let heredoc = toks("@doc \"\"\"\n  Hello \"there\"\n  \"\"\"\nx");
    assert_eq!(
        heredoc[2],
        Tok::Str {
            value: "Hello \"there\"".into(),
            interpolated: false
        }
    );
    assert_eq!(toks("a :: b")[1], Tok::Op("::".into()));
    assert_eq!(toks("x?: 1")[0], Tok::Key("x?".into()));
    assert_eq!(toks("?a")[0], Tok::Char("?a".into()));
    assert_eq!(
        toks("\"/#{a <> \"}\"}\"")[0],
        Tok::Str {
            value: "/#{a <> \"}\"}".into(),
            interpolated: true
        }
    );
    assert_eq!(toks(":\"foo bar\"")[0], Tok::Atom("foo bar".into()));
    assert_eq!(toks("x not in y")[1], Tok::Op("not in".into()));
    assert_eq!(
        toks("~H\"\"\"\n<div>{@x}</div>\n\"\"\"")[0],
        Tok::Sigil {
            letter: "H".into(),
            content: "<div>{@x}</div>".into(),
            modifiers: String::new()
        }
    );
    assert_eq!(
        toks("\"/\\u0061\\x62\\u{63}\\s\"")[0],
        Tok::Str {
            value: "/abc ".into(),
            interpolated: false
        }
    );
    assert_eq!(toks("~~~x")[0], Tok::Op("~~~".into()));
}
