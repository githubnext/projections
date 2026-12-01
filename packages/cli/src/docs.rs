//! Where the documentation is read, and the agent prompt files bundled with the CLI.
//!
//! Links for people go to the repository's Markdown on GitHub: [`DOCS_BASE`] followed by a file's path from the
//! repository root. Repoint it here (and `DOCS_BASE` in the VS Code extension and `tools/scripts/reference-docs.mjs`)
//! when the repository moves.

/// The repository's files on GitHub; a documentation link is this followed by a path such as `docs/guides/comparators.md`.
#[macro_export]
macro_rules! docs_base {
    () => {
        "https://github.com/githubnext/projections/blob/main/"
    };
}

/// The repository's files on GitHub, for documentation links.
pub const DOCS_BASE: &str = docs_base!();

/// The agent prompt files (`docs/agents/*.md`), as `projections help agents NAME` prints them. Each guides a coding
/// agent through one task; they are generated from the setup pages by `tools/scripts/reference-docs.mjs`.
pub const AGENT_PROMPTS: &[(&str, &str, &str)] = &[
    (
        "explore",
        "find the projections that apply here, try them on recent pull requests and keep the useful ones",
        include_str!("../../../docs/agents/explore.md"),
    ),
    (
        "create-projection",
        "build a projection of something only this codebase has",
        include_str!("../../../docs/agents/create-projection.md"),
    ),
    (
        "ci",
        "add Projections to the repository's CI: read its workflows and propose where the step goes",
        include_str!("../../../docs/agents/ci.md"),
    ),
    (
        "install",
        "install the CLI (also on GitHub, for agents without it)",
        include_str!("../../../docs/agents/install.md"),
    ),
];

/// The agent prompt named `name`, without its generated-file comment.
pub fn agent_prompt(name: &str) -> Option<&'static str> {
    AGENT_PROMPTS
        .iter()
        .find(|(id, _, _)| *id == name)
        .map(|(_, _, text)| strip_generated(text))
}

fn strip_generated(text: &str) -> &str {
    match text.strip_prefix("<!--").and_then(|rest| rest.split_once("-->\n")) {
        Some((_, body)) => body.trim_start(),
        None => text,
    }
}

/// A prompt longer than this, with at least [`SECTIONS`] `###` sections, prints as its overview and a table of its
/// sections, each printed on its own by name.
const SECTIONED: usize = 16 * 1024;
const SECTIONS: usize = 4;

/// One section of a long prompt: its name (`the-loop`), its heading and its text, heading included.
pub struct Section<'a> {
    pub name: String,
    pub title: &'a str,
    pub text: &'a str,
}

/// A prompt's overview (what comes before its first `###` section) and its sections; no sections when the prompt is
/// short enough to print whole.
pub fn prompt_sections(prompt: &str) -> (&str, Vec<Section<'_>>) {
    if prompt.len() <= SECTIONED {
        return (prompt, Vec::new());
    }
    let starts: Vec<usize> = prompt.match_indices("\n### ").map(|(at, _)| at + 1).collect();
    let Some(&first) = starts.first().filter(|_| starts.len() >= SECTIONS) else {
        return (prompt, Vec::new());
    };
    let sections = starts
        .iter()
        .enumerate()
        .map(|(index, &start)| {
            let end = starts.get(index + 1).copied().unwrap_or(prompt.len());
            let text = &prompt[start..end];
            let title = text["### ".len()..].lines().next().unwrap_or_default().trim();
            Section {
                name: slug(title),
                title,
                text: text.trim_end(),
            }
        })
        .collect();
    (prompt[..first].trim_end(), sections)
}

/// A heading as a section name: lowercase words joined by `-`.
fn slug(title: &str) -> String {
    title
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The first sentence of a section's prose, on one line, for its table of contents entry: code blocks are skipped,
/// and a list's first item is read as prose.
fn first_sentence(text: &str) -> String {
    let mut fenced = false;
    let mut paragraph: Vec<&str> = Vec::new();
    for line in text.lines().skip(1) {
        let line = line.trim();
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if line.is_empty() {
            if paragraph.is_empty() {
                continue;
            }
            break;
        }
        paragraph.push(line.trim_start_matches("- "));
    }
    let paragraph = paragraph.join(" ");
    let end = paragraph.find(". ").map_or(paragraph.len(), |at| at + 1);
    let sentence = &paragraph[..end];
    if sentence.chars().count() > 160 {
        format!("{}…", sentence.chars().take(159).collect::<String>().trim_end())
    } else {
        sentence.to_owned()
    }
}

/// What `projections help agents NAME [SECTION…]` prints: a long prompt's overview and table of contents, or the
/// sections named; a short prompt, or `all`, whole.
pub fn agent_prompt_text(name: &str, sections: &[String], all: bool) -> Result<String, String> {
    let prompt = agent_prompt(name).ok_or_else(|| format!("No agent prompt named {name}; `projections help agents` lists them"))?;
    let (overview, parts) = prompt_sections(prompt);
    if all || parts.is_empty() {
        if let Some(section) = sections.first().filter(|_| parts.is_empty()) {
            return Err(format!(
                "The agent prompt {name} has no sections; `projections help agents {name}` prints it ({section})"
            ));
        }
        return Ok(prompt.to_owned());
    }
    if sections.is_empty() {
        let width = parts.iter().map(|part| part.name.len()).max().unwrap_or(0) + 2;
        let mut text = format!(
            "{overview}\n\n## Sections\n\nThis guide is in sections; read each before the step that needs it, and every one your task reaches before you build. Print sections with `projections help agents {name} <section>...`, or the whole guide with `projections help agents {name} --all`. A link such as `#extractor` names a section.\n\n"
        );
        for part in &parts {
            let name = format!("`{}`", part.name);
            text.push_str(&format!("- {name:width$}  {}: {}\n", part.title, first_sentence(part.text)));
        }
        return Ok(text);
    }
    let mut text = String::new();
    for wanted in sections {
        let wanted = slug(wanted.trim_start_matches('#'));
        let part = parts.iter().find(|part| part.name == wanted).ok_or_else(|| {
            format!(
                "The agent prompt {name} has no section {wanted}; its sections are {}",
                parts.iter().map(|part| part.name.as_str()).collect::<Vec<_>>().join(", ")
            )
        })?;
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(part.text);
    }
    text.push('\n');
    Ok(text)
}

/// The list `projections help agents` prints.
pub fn agent_prompt_list() -> String {
    let width = AGENT_PROMPTS.iter().map(|(id, _, _)| id.len()).max().unwrap_or(0);
    let mut text = String::from(
        "Prompts for a coding agent; `projections help agents NAME` prints one for the agent to follow (a long one, its overview and \
         sections: `projections help agents NAME SECTION...` prints sections, `--all` the whole prompt):\n\n",
    );
    for (id, summary, _) in AGENT_PROMPTS {
        text.push_str(&format!("  {id:width$}  {summary}\n"));
    }
    text.push_str(
        "\nThe skill `projections init` writes (projections/SKILL.md in the skills directory the repository uses, else .agents/skills, which GitHub Copilot, OpenAI Codex, Cursor and Gemini CLI read; `--claude` adds it to .claude/skills for Claude Code, `--skills-dir` chooses another directory and `--no-skill` writes none) holds `projections help authoring`.\n",
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prompt_is_bundled_and_points_at_no_website() {
        for (id, _, _) in AGENT_PROMPTS {
            let prompt = agent_prompt(id).unwrap();
            assert!(prompt.starts_with("# "), "{id}");
            assert!(!prompt.contains("githubnext.com/docs"), "{id} links the website");
        }
        assert!(agent_prompt("nope").is_none());
        assert!(agent_prompt_list().contains("create-projection"));
    }

    #[test]
    fn a_long_prompt_prints_its_overview_and_sections_by_name() {
        let whole = agent_prompt("create-projection").unwrap();
        let overview = agent_prompt_text("create-projection", &[], false).unwrap();
        assert!(overview.len() < whole.len() / 4, "{} of {}", overview.len(), whole.len());
        assert!(overview.starts_with("# Create a projection"));
        assert!(overview.contains("## Sections"));
        assert!(overview.contains("- `custom-renderer`"), "{overview}");
        let renderer = agent_prompt_text("create-projection", &["custom-renderer".into()], false).unwrap();
        assert!(renderer.starts_with("### Custom renderer\n"), "{renderer}");
        assert!(!renderer.contains("### Comparator"));
        // Its capabilities come before its build commands.
        assert!(renderer.find("drawsRelationships").unwrap() < renderer.find("npm run build").unwrap());
        let two = agent_prompt_text("create-projection", &["#extractor".into(), "Definition".into()], false).unwrap();
        assert!(two.starts_with("### Extractor\n") && two.contains("\n### Definition\n"));
        assert_eq!(agent_prompt_text("create-projection", &[], true).unwrap(), whole);
        let error = agent_prompt_text("create-projection", &["nope".into()], false).unwrap_err();
        assert!(error.contains("its sections are show-the-person,"), "{error}");
        // A short prompt, or one of few sections, prints whole.
        assert_eq!(agent_prompt_text("ci", &[], false).unwrap(), agent_prompt("ci").unwrap());
        assert_eq!(agent_prompt_text("install", &[], false).unwrap(), agent_prompt("install").unwrap());
    }

    #[test]
    fn the_docs_base_is_a_github_tree() {
        assert!(DOCS_BASE.starts_with("https://github.com/") && DOCS_BASE.ends_with('/'));
    }
}
