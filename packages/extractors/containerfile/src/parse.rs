//! The reader: a Containerfile's text, parsed with `tree-sitter-containerfile` into the typed [`Containerfile`] model.
//! Nothing runs: variables are expanded only from the defaults the file itself declares (`ARG`, `ENV`), and one it
//! declares none for stays as written.

use crate::model::{BuildStage, Containerfile, Flag, FromInstruction, ImageReference, Instruction, Variable};
use crate::shell;
use anyhow::{Result, anyhow};
use std::collections::BTreeMap;
use tree_sitter::{Node, Parser};

/// A line of a file the grammar rejects.
#[derive(Debug)]
pub struct SyntaxError {
    /// Its 1-based line.
    pub line: usize,
}

impl std::fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {} isn't valid Containerfile syntax", self.line)
    }
}

impl std::error::Error for SyntaxError {}

/// What the variables in scope expand to: `None` for one declared without a default.
type Scope = BTreeMap<String, Option<String>>;

/// `text`, the file at `path`, read into the model; failing, naming the first line the grammar rejects, when it isn't
/// a Containerfile.
pub fn parse(path: &str, text: &str) -> Result<Containerfile> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_containerfile::LANGUAGE.into())
        .map_err(|error| anyhow!("the Containerfile grammar can't be loaded: {error}"))?;
    let tree = parser.parse(text, None).ok_or_else(|| anyhow!("the parser stopped"))?;
    let root = tree.root_node();
    if root.has_error() {
        let line = first_error(root).map_or(1, |node| node.start_position().row + 1);
        return Err(SyntaxError { line }.into());
    }
    let escape = escape_character(text);
    let mut file = Containerfile {
        path: path.to_owned(),
        ..Containerfile::default()
    };
    let mut globals = Scope::new();
    let mut scope = Scope::new();
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        match node.kind() {
            "comment" => {}
            "from_instruction" => {
                scope = Scope::new();
                let from = from(node, text, &globals);
                let name = node.child_by_field_name("as").map(|alias| source(alias, text).to_owned());
                let index = file.stages.len();
                file.stages.push(BuildStage {
                    index,
                    name,
                    from,
                    ..BuildStage::default()
                });
            }
            kind => {
                let Some(stage) = file.stages.last_mut() else {
                    // Before the first FROM, only ARG may come: what it declares is in scope for FROM.
                    if kind == "arg_instruction" {
                        let instruction = instruction(node, text, escape, &globals);
                        declare(&mut globals, &instruction.variables, None);
                        file.global_args.extend(instruction.variables);
                    }
                    continue;
                };
                let mut instruction = instruction(node, text, escape, &scope);
                match instruction.keyword.as_str() {
                    "ARG" => declare(&mut scope, &instruction.variables, Some(&globals)),
                    "ENV" => declare(&mut scope, &instruction.variables, None),
                    "RUN" => {
                        let script = run_script(node, text, escape);
                        let expand = |word: &str| expand(word, &scope).0;
                        match shell::pipelines(&script, &expand) {
                            Ok(pipelines) => instruction.run = pipelines,
                            Err(why) => file.skipped.push(format!("the RUN on line {}, {why}", instruction.line)),
                        }
                    }
                    _ => {}
                }
                stage.instructions.push(instruction);
            }
        }
    }
    set_keys(&mut file.stages);
    Ok(file)
}

/// Sets each stage's [`BuildStage::key`]: its name in lower case, else the last part of its image's name, made unique
/// among the file's stages with `-2`, `-3`….
fn set_keys(stages: &mut [BuildStage]) {
    let mut taken: Vec<String> = stages
        .iter()
        .filter_map(|stage| stage.name.as_deref().map(str::to_ascii_lowercase))
        .collect();
    for stage in stages.iter_mut() {
        if let Some(name) = &stage.name {
            stage.key = name.to_ascii_lowercase();
            continue;
        }
        let last = stage.from.image.name.rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
        let base: String = last
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let base = match base.trim_matches('-') {
            "" => "stage".to_owned(),
            trimmed => trimmed.to_owned(),
        };
        let key = (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
            .find(|key| !taken.contains(key))
            .unwrap_or_default();
        taken.push(key.clone());
        stage.key = key;
    }
}

/// The first node the grammar couldn't read, depth first.
fn first_error(node: Node<'_>) -> Option<Node<'_>> {
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).filter(Node::has_error).find_map(first_error)
}

/// The escape character a `# escape=` parser directive sets, else a backslash.
fn escape_character(text: &str) -> char {
    for line in text.lines() {
        let Some(directive) = line.trim().strip_prefix('#') else { break };
        if let Some((name, value)) = directive.split_once('=')
            && name.trim().eq_ignore_ascii_case("escape")
            && let Some(c) = value.trim().chars().next()
        {
            return c;
        }
    }
    '\\'
}

/// The text of `node`.
fn source<'t>(node: Node<'_>, text: &'t str) -> &'t str {
    &text[node.byte_range()]
}

/// A `FROM`: its image, with the global `ARG`s expanded, its platform and line.
fn from(node: Node<'_>, text: &str, globals: &Scope) -> FromInstruction {
    let mut cursor = node.walk();
    let mut from = FromInstruction {
        line: node.start_position().row + 1,
        ..FromInstruction::default()
    };
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "image_spec" => {
                from.written = source(child, text).to_owned();
                let (expanded, unresolved) = expand(&from.written, globals);
                from.image = ImageReference::parse(&expanded, unresolved);
            }
            "param" => {
                let flag = flag(source(child, text));
                if flag.name == "platform" {
                    from.platform = flag.value;
                }
            }
            _ => {}
        }
    }
    from
}

/// A flag as written (`--checksum=sha256:…`), split into its name and value.
fn flag(written: &str) -> Flag {
    let written = written.trim_start_matches('-');
    match written.split_once('=') {
        Some((name, value)) => Flag {
            name: name.to_owned(),
            value: Some(value.to_owned()),
        },
        None => Flag {
            name: written.to_owned(),
            value: None,
        },
    }
}

/// An instruction after `FROM`, with its flags, arguments and declared variables; a `RUN`'s commands are read apart.
fn instruction(node: Node<'_>, text: &str, escape: char, scope: &Scope) -> Instruction {
    let keyword = node.kind().trim_end_matches("_instruction").to_ascii_uppercase();
    let whole = joined(source(node, text), escape);
    let mut instruction = Instruction {
        text: whole.split_once(char::is_whitespace).map_or("", |(_, rest)| rest.trim()).to_owned(),
        keyword,
        line: node.start_position().row + 1,
        ..Instruction::default()
    };
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "param" | "mount_param" => instruction.flags.push(flag(source(child, text))),
            "path" => instruction.arguments.push(expand(&joined(source(child, text), escape), scope).0),
            "json_string_array" => {
                let mut strings = child.walk();
                instruction.arguments.extend(
                    child
                        .named_children(&mut strings)
                        .map(|string| expand(&shell::unquote(source(string, text)), scope).0),
                );
            }
            "arg_pair" | "env_pair" => {
                let name = child.child_by_field_name("name").map(|name| source(name, text).to_owned());
                let value = child
                    .child_by_field_name("default")
                    .or_else(|| child.child_by_field_name("value"))
                    .map(|value| shell::value(&joined(source(value, text), escape), &|text| expand(text, scope).0));
                if let Some(name) = name {
                    instruction.variables.push(Variable { name, value });
                }
            }
            _ => {}
        }
    }
    instruction
}

/// The shell script a `RUN` runs: its heredoc's content, else its shell form's text with continuations joined.
fn run_script(node: Node<'_>, text: &str, escape: char) -> String {
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
    let heredocs: Vec<String> = children
        .iter()
        .filter(|child| child.kind() == "heredoc_block")
        .flat_map(|block| {
            let mut inner = block.walk();
            block
                .named_children(&mut inner)
                .filter(|part| part.kind() == "heredoc_content")
                .map(|content| source(content, text).to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    if !heredocs.is_empty() {
        return heredocs.join("\n");
    }
    children
        .iter()
        .find(|child| child.kind() == "shell_command")
        .map(|command| joined(source(*command, text), escape))
        .unwrap_or_default()
}

/// `written` with its line continuations joined as the builder joins them: the escape character and the line break
/// after it removed, nothing put in their place, and the empty and comment lines inside a continuation dropped.
fn joined(written: &str, escape: char) -> String {
    let mut out = String::new();
    let mut continuing = false;
    for line in written.lines() {
        let trimmed = line.trim_start();
        if continuing && (trimmed.is_empty() || trimmed.starts_with('#')) {
            continue;
        }
        match line.trim_end().strip_suffix(escape) {
            Some(continued) => out.push_str(continued),
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
        continuing = line.trim_end().ends_with(escape);
    }
    out.trim_end().to_owned()
}

/// Declares `variables` in `scope`: an `ARG` without a default takes the global one's (`globals`), if there is one.
fn declare(scope: &mut Scope, variables: &[Variable], globals: Option<&Scope>) {
    for variable in variables {
        let inherited = || globals.and_then(|globals| globals.get(&variable.name).cloned().flatten());
        let value = variable.value.clone().or_else(inherited);
        scope.insert(variable.name.clone(), value);
    }
}

/// `text` with `$NAME`, `${NAME}` and `${NAME:-default}` expanded from `scope`, and the variables it couldn't expand,
/// left as written. `$(…)` and anything else after a `$` stays as written.
pub(crate) fn expand(text: &str, scope: &Scope) -> (String, Vec<String>) {
    let mut out = String::with_capacity(text.len());
    let mut unresolved = vec![];
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let (written, name, fallback, length) = if let Some(braced) = after.strip_prefix('{') {
            let Some(end) = braced.find('}') else {
                // An unclosed `${` is text, as written.
                out.push_str(&rest[at..]);
                rest = "";
                break;
            };
            let inner = &braced[..end];
            let (name, fallback) = match inner.split_once(":-").or_else(|| inner.split_once('-')) {
                Some((name, fallback)) => (name, Some(fallback)),
                None => (inner, None),
            };
            (&rest[at..at + end + 3], name, fallback, end + 3)
        } else {
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            (&rest[at..at + end + 1], &after[..end], None, end + 1)
        };
        let valid = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        match (valid, scope.get(name).cloned().flatten(), fallback) {
            (true, Some(value), _) => out.push_str(&value),
            (true, None, Some(fallback)) => out.push_str(fallback),
            (true, None, _) => {
                out.push_str(written);
                unresolved.push(written.to_owned());
            }
            (false, ..) => out.push_str(written),
        }
        rest = &rest[at + length..];
    }
    out.push_str(rest);
    (out, unresolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_expand_from_declared_defaults_only() {
        let scope = Scope::from([("V".to_owned(), Some("1.2.3".to_owned())), ("NONE".to_owned(), None)]);
        assert_eq!(expand("node-v${V}-$V.tgz", &scope), ("node-v1.2.3-1.2.3.tgz".to_owned(), vec![]));
        assert_eq!(
            expand("${NONE:-9}/${MISSING}", &scope),
            ("9/${MISSING}".to_owned(), vec!["${MISSING}".to_owned()])
        );
        assert_eq!(expand("$(uname -m) cost $5", &scope).0, "$(uname -m) cost $5");
    }

    #[test]
    fn an_unclosed_brace_stays_as_written_once() {
        let scope = Scope::from([("V".to_owned(), Some("1".to_owned()))]);
        assert_eq!(expand("a-$V-${V", &scope), ("a-1-${V".to_owned(), vec![]));
    }

    #[test]
    fn continuations_join_and_drop_comment_lines() {
        assert_eq!(joined("RUN a \\\n  # note\n  && b", '\\'), "RUN a   && b");
        assert_eq!(joined("RUN a `\n && b", '`'), "RUN a  && b");
    }

    #[test]
    fn a_continuation_inserts_nothing_and_skips_empty_lines() {
        assert_eq!(
            joined("RUN curl https://example.com/a\\\nb.tgz", '\\'),
            "RUN curl https://example.com/ab.tgz"
        );
        assert_eq!(joined("RUN a \\\n\n   \n  && b", '\\'), "RUN a   && b");
    }

    #[test]
    fn an_escape_directive_sets_the_continuation_character() {
        assert_eq!(escape_character("# escape=`\nFROM scratch\n"), '`');
        assert_eq!(escape_character("FROM scratch\n# escape=`\n"), '\\');
    }

    #[test]
    fn image_references_split_into_name_tag_and_digest() {
        let image = ImageReference::parse("registry.example.com:5000/team/base:1.2@sha256:abc", vec![]);
        assert_eq!(image.name, "registry.example.com:5000/team/base");
        assert_eq!(image.tag.as_deref(), Some("1.2"));
        assert_eq!(image.digest.as_deref(), Some("sha256:abc"));
        assert_eq!(image.registry(), Some("registry.example.com:5000"));
        assert_eq!(ImageReference::parse("node", vec![]).registry(), None);
    }
}
