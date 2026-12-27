//! The reader: a Containerfile's text, parsed with `tree-sitter-containerfile` into the typed [`Containerfile`] model.
//! Nothing runs: variables are expanded only from the defaults the file itself declares (`ARG`, `ENV`), and one it
//! declares none for stays as written.

use crate::expand::{Budget, Expander, MAX_FILE_EXPANDED, Scope, expand_within};
use crate::model::{BuildStage, Containerfile, Flag, FromInstruction, ImageReference, Instruction, Variable};
use crate::shell;
use anyhow::{Result, anyhow};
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
    let budget = Budget::new();
    let mut globals = Scope::new();
    // What is in scope in the stage being read: its ARGs and ENV; and its ENV alone, which a later stage built on it
    // starts with. `envs` holds each earlier stage's ENV, by index.
    let mut scope = Scope::new();
    let mut env = Scope::new();
    let mut envs: Vec<Scope> = vec![];
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        match node.kind() {
            "comment" => {}
            "from_instruction" => {
                if !file.stages.is_empty() {
                    envs.push(std::mem::take(&mut env));
                }
                let (from, spent) = from(node, text, &globals, &budget);
                if let Some(why) = spent {
                    file.skipped.push(too_long("FROM", from.line, &why));
                }
                // A stage built on an earlier one starts with its ENV, as the builder starts it from that stage's
                // image; its ARGs aren't, each stage declaring its own. The copy draws on the file's budget.
                if let Some(parent) = builds_on(&file.stages, &from.image) {
                    let inherited = &envs[parent];
                    let size = inherited
                        .iter()
                        .map(|(name, value)| name.len() + value.as_ref().map_or(0, String::len))
                        .sum();
                    if budget.take(size) {
                        env = inherited.clone();
                    } else {
                        file.skipped.push(format!(
                            "the ENV the FROM on line {} inherits, past the {MAX_FILE_EXPANDED} bytes a file's variables may expand to in all",
                            from.line
                        ));
                    }
                }
                scope = env.clone();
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
                        let instruction = instruction(node, text, escape, &globals, &budget, &mut file.skipped);
                        declare(&mut globals, &instruction.variables, None);
                        file.global_args.extend(instruction.variables);
                    }
                    continue;
                };
                let mut instruction = instruction(node, text, escape, &scope, &budget, &mut file.skipped);
                match instruction.keyword.as_str() {
                    // ENV wins over an ARG of the same name, whichever comes first, as the builder has it.
                    "ARG" => {
                        let args: Vec<Variable> = instruction
                            .variables
                            .iter()
                            .filter(|arg| !env.contains_key(&arg.name))
                            .cloned()
                            .collect();
                        declare(&mut scope, &args, Some(&globals));
                    }
                    "ENV" => {
                        declare(&mut scope, &instruction.variables, None);
                        declare(&mut env, &instruction.variables, None);
                    }
                    "RUN" => {
                        let script = run_script(node, text, escape);
                        let expander = Expander::new(&scope, &budget);
                        let expand = |word: &str| expander.expand(word).0;
                        match (shell::pipelines(&script, &expand), expander.spent()) {
                            (Ok(_), Some(why)) => file.skipped.push(too_long("RUN", instruction.line, &why)),
                            (Ok(pipelines), None) => instruction.run = pipelines,
                            (Err(why), _) => file.skipped.push(format!("the RUN on line {}, {why}", instruction.line)),
                        }
                    }
                    _ => {}
                }
                stage.instructions.push(instruction);
            }
        }
    }
    crate::model::set_keys(&mut file.stages);
    Ok(file)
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

/// The skipped note of the instruction `keyword` on `line`, whose expansions are incomplete for the reason `why`
/// gives ([`Expander::spent`]).
fn too_long(keyword: &str, line: usize, why: &str) -> String {
    format!("the {keyword} on line {line}, {why}")
}

/// A `FROM`: its image, with the global `ARG`s expanded, its platform and line; and, when its expansion went past a
/// limit, why, its image then read with none of them expanded.
fn from(node: Node<'_>, text: &str, globals: &Scope, budget: &Budget) -> (FromInstruction, Option<String>) {
    let mut cursor = node.walk();
    let mut from = FromInstruction {
        line: node.start_position().row + 1,
        ..FromInstruction::default()
    };
    let mut spent = None;
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "image_spec" => {
                from.written = source(child, text).to_owned();
                let expander = Expander::new(globals, budget);
                let (mut expanded, mut unresolved) = expander.expand(&from.written);
                spent = expander.spent();
                if spent.is_some() {
                    (expanded, unresolved) = expand_within(&from.written, &Scope::new(), usize::MAX).unwrap_or_default();
                }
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
    (from, spent)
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
/// One whose expansions go past a limit ([`Expander::spent`]) is noted in `skipped` and kept without arguments, its variables
/// declared without values.
fn instruction(node: Node<'_>, text: &str, escape: char, scope: &Scope, budget: &Budget, skipped: &mut Vec<String>) -> Instruction {
    let expander = Expander::new(scope, budget);
    let expand = |text: &str| expander.expand(text).0;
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
            "path" => instruction.arguments.push(expand(&joined(source(child, text), escape))),
            "json_string_array" => {
                let mut strings = child.walk();
                instruction.arguments.extend(
                    child
                        .named_children(&mut strings)
                        .map(|string| expand(&shell::unquote(source(string, text)))),
                );
            }
            "arg_pair" | "env_pair" => {
                let name = child.child_by_field_name("name").map(|name| source(name, text).to_owned());
                let value = child
                    .child_by_field_name("default")
                    .or_else(|| child.child_by_field_name("value"))
                    .map(|value| shell::value(&joined(source(value, text), escape), &expand));
                if let Some(name) = name {
                    instruction.variables.push(Variable { name, value });
                }
            }
            _ => {}
        }
    }
    if let Some(why) = expander.spent() {
        skipped.push(too_long(&instruction.keyword, instruction.line, &why));
        instruction.arguments.clear();
        for variable in &mut instruction.variables {
            variable.value = None;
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

/// The index of the earlier stage `image` names, if it names one: by its name, whatever its case, with no tag or
/// digest, as [`crate::recognizers::base_images`] reads it.
fn builds_on(earlier: &[BuildStage], image: &ImageReference) -> Option<usize> {
    if image.tag.is_some() || image.digest.is_some() {
        return None;
    }
    earlier.iter().find(|stage| stage.is_named(&image.name)).map(|stage| stage.index)
}

/// Declares `variables` in `scope`: an `ARG` without a default takes the global one's (`globals`), if there is one.
fn declare(scope: &mut Scope, variables: &[Variable], globals: Option<&Scope>) {
    for variable in variables {
        let inherited = || globals.and_then(|globals| globals.get(&variable.name).cloned().flatten());
        let value = variable.value.clone().or_else(inherited);
        scope.insert(variable.name.clone(), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
