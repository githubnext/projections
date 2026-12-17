//! Parse: a file's SQL, in a dialect, as its statements. Each statement is tokenized and parsed on its own, so one the
//! parser doesn't know is a statement without a tree rather than the end of the file.

use crate::dialect::Dialect;
use crate::text::{Source, Tokens};
use anyhow::{Result, anyhow};
use sqlparser::ast;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan, Tokenizer, Whitespace};

/// A comment, where it is and its text without `--`, `#` or `/* */`, trimmed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub line: usize,
    pub column: usize,
    pub text: String,
}

#[derive(Default)]
struct Chunk {
    tokens: Vec<TokenWithSpan>,
    comments: Vec<Comment>,
    /// The line the statement before it ends on, `0` for the first.
    after: usize,
}

/// A file's SQL, split into statements at their semicolons.
pub struct Script<'a> {
    source: Source<'a>,
    dialect: Dialect,
    chunks: Vec<Chunk>,
}

/// One statement: its tokens (without whitespace and comments), the comments from the end of the one before it to its
/// own end, and what the parser read it as.
pub struct Statement<'s, 'a> {
    pub tokens: Tokens<'s, 'a>,
    pub comments: &'s [Comment],
    after: usize,
    /// The parser's tree, when it read every token: `None` for a statement it doesn't know, or one it read only the
    /// start of.
    pub ast: Option<ast::Statement>,
}

impl<'s, 'a> Statement<'s, 'a> {
    /// The line the statement starts on.
    pub fn line(&self) -> usize {
        self.tokens.line()
    }

    /// The leading words, upper-cased: `CREATE`, `TABLE`, ...
    pub fn words(&self) -> Vec<String> {
        self.tokens.words()
    }

    /// Its kind, as a note names it: `CREATE FUNCTION`, `ALTER TABLE`.
    pub fn kind(&self) -> String {
        kind(&self.words())
    }

    /// The comments on the lines above it, after the line the statement before it ends on.
    pub fn leading(&self) -> Vec<&'s Comment> {
        let line = self.line();
        self.comments.iter().filter(|c| c.line > self.after && c.line < line).collect()
    }
}

/// A statement's kind, as a note names it: `CREATE FUNCTION`, `ALTER TABLE`.
pub fn kind(words: &[String]) -> String {
    const MODIFIERS: [&str; 12] = [
        "OR",
        "REPLACE",
        "UNIQUE",
        "MATERIALIZED",
        "TEMPORARY",
        "TEMP",
        "UNLOGGED",
        "ONLY",
        "IF",
        "NOT",
        "EXISTS",
        "ON",
    ];
    let mut kept = words.iter().filter(|word| !MODIFIERS.contains(&word.as_str()));
    match (kept.next(), kept.next()) {
        (Some(verb), Some(object)) if matches!(verb.as_str(), "CREATE" | "ALTER" | "DROP" | "COMMENT" | "GRANT") => {
            format!("{verb} {object}")
        }
        (Some(verb), _) => verb.clone(),
        _ => "statement".into(),
    }
}

fn comment(token: &TokenWithSpan) -> Option<Comment> {
    let text = match &token.token {
        Token::Whitespace(Whitespace::SingleLineComment { comment, .. }) => comment.trim(),
        Token::Whitespace(Whitespace::MultiLineComment(comment)) => comment.trim(),
        _ => return None,
    };
    Some(Comment {
        line: usize::try_from(token.span.start.line).unwrap_or_default(),
        column: usize::try_from(token.span.start.column).unwrap_or_default(),
        text: text.to_owned(),
    })
}

impl<'a> Script<'a> {
    /// The statements of `source`, from the file `path`, tokenized in `dialect`; text the tokenizer can't read (an
    /// unclosed string or comment) fails, with its line.
    pub fn parse(source: &'a str, path: &str, dialect: Dialect) -> Result<Self> {
        let parser = dialect.parser();
        let tokens = Tokenizer::new(&*parser, source)
            .tokenize_with_location()
            .map_err(|error| anyhow!("{path}:{}: {}", error.location.line, error.message))?;
        let mut chunks = Vec::new();
        let mut chunk = Chunk::default();
        for token in tokens {
            match token.token {
                Token::SemiColon => {
                    if !chunk.tokens.is_empty() {
                        let after = usize::try_from(token.span.end.line).unwrap_or_default();
                        chunks.push(std::mem::replace(&mut chunk, Chunk { after, ..Chunk::default() }));
                    }
                }
                Token::Whitespace(_) => chunk.comments.extend(comment(&token)),
                _ => chunk.tokens.push(token),
            }
        }
        if !chunk.tokens.is_empty() {
            chunks.push(chunk);
        }
        Ok(Script {
            source: Source::new(source),
            dialect,
            chunks,
        })
    }

    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    /// The source, to read the text between tokens.
    pub fn source(&self) -> &Source<'a> {
        &self.source
    }

    /// Each statement, parsed.
    pub fn statements(&self) -> impl Iterator<Item = Statement<'_, 'a>> {
        let parser = self.dialect.parser();
        self.chunks.iter().map(move |chunk| {
            let tokens = Tokens::new(&self.source, chunk.tokens.clone());
            let ast = parse(&*parser, &tokens);
            Statement {
                tokens,
                comments: &chunk.comments,
                after: chunk.after,
                ast,
            }
        })
    }
}

/// The tree of a statement's `tokens`, when the parser reads all of them.
fn parse(dialect: &dyn sqlparser::dialect::Dialect, tokens: &Tokens) -> Option<ast::Statement> {
    let mut parser = Parser::new(dialect).with_tokens_with_locations(tokens.tokens.clone());
    let statement = parser.parse_statement().ok()?;
    let mut rest = Vec::new();
    loop {
        match parser.next_token().token {
            Token::EOF => break,
            Token::Word(word) => rest.push(word.value.to_ascii_uppercase()),
            other => rest.push(other.to_string()),
        }
    }
    // pg_dump ends a materialized view `WITH NO DATA`, which the parser leaves.
    let materialized = matches!(&statement, ast::Statement::CreateView(view) if view.materialized);
    let complete = rest.is_empty() || materialized && (rest == ["WITH", "NO", "DATA"] || rest == ["WITH", "DATA"]);
    complete.then_some(statement)
}
