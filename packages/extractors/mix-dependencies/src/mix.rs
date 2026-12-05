//! `mix.lock` and `mix.exs`, read as data: each locked package with its source
//! and the dependencies Hex records for it, and the dependencies a project's
//! `deps` list declares. Nothing is evaluated.

use crate::term::{Parser, Term, parse};
use anyhow::{Context as _, Result, bail};

/// One dependency a locked package or a project declares.
#[derive(Clone, Debug, Default)]
pub(crate) struct Dependency {
    pub name: String,
    pub requirement: Option<String>,
    pub optional: bool,
    /// The environments it is limited to (`only: [:dev, :test]`).
    pub only: Vec<String>,
    /// A sibling umbrella application (`in_umbrella: true`).
    pub in_umbrella: bool,
    /// A local directory (`path: "../shared"`), which the lockfile never records.
    pub path: Option<String>,
}

#[derive(Debug)]
pub(crate) struct Locked {
    /// The application name the lockfile keys it by.
    pub name: String,
    /// `hex`, `git`, or another SCM a Mix plugin adds.
    pub scm: String,
    /// The Hex package, when it isn't named as the application is.
    pub package: Option<String>,
    pub version: Option<String>,
    /// A Hex package's repository (`hexpm`, `hexpm:acme`) or a Git dependency's URL.
    pub source: Option<String>,
    /// The commit a Git dependency is locked at, and how it was asked for (`branch`, `tag`, `ref`).
    pub revision: Option<String>,
    pub git: Vec<(String, String)>,
    /// The build tools that compile it (`mix`, `rebar3`, `make`).
    pub managers: Vec<String>,
    pub dependencies: Vec<Dependency>,
    pub line: usize,
}

fn atoms(term: Option<&Term>) -> Vec<String> {
    match term {
        Some(Term::Atom(atom)) => vec![atom.clone()],
        Some(Term::List(items)) => items.iter().filter_map(Term::atom).map(str::to_owned).collect(),
        _ => vec![],
    }
}

fn truthy(term: Option<&Term>) -> bool {
    term.and_then(Term::atom) == Some("true")
}

/// A dependency tuple: `{:name, requirement, options}`, `{:name, requirement}` or `{:name, options}`.
pub(crate) fn dependency(term: &Term) -> Option<Dependency> {
    let Term::Tuple(items) = term else {
        return None;
    };
    let name = items.first()?.atom()?.to_owned();
    let (requirement, options) = match &items[1..] {
        [Term::String(requirement)] => (Some(requirement.clone()), None),
        [Term::String(requirement), options] => (Some(requirement.clone()), Some(options)),
        [Term::Atom(nil)] if nil == "nil" => (None, None),
        [Term::Atom(nil), options] if nil == "nil" => (None, Some(options)),
        [options @ Term::List(_)] => (None, Some(options)),
        [] => (None, None),
        _ => return None,
    };
    let option = |key: &str| options.and_then(|options| options.get(key));
    Some(Dependency {
        name,
        requirement,
        optional: truthy(option("optional")),
        only: atoms(option("only")),
        in_umbrella: truthy(option("in_umbrella")),
        path: option("path").and_then(Term::string).map(str::to_owned),
    })
}

pub(crate) fn lockfile(text: &str) -> Result<Vec<Locked>> {
    let Term::Map(entries) = parse(text)? else {
        bail!("expected a map of locked dependencies");
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut locked = vec![];
    for (key, value) in entries {
        let name = match &key {
            Term::Atom(name) | Term::String(name) => name.clone(),
            _ => bail!("expected a dependency name as a key"),
        };
        let line = lines
            .iter()
            .position(|line| {
                let line = line.trim_start();
                line.starts_with(&format!("\"{name}\":")) || line.starts_with(&format!("\"{name}\" =>"))
            })
            .map_or(1, |index| index + 1);
        let Term::Tuple(items) = value else {
            bail!("line {line}: {name} is locked as something other than a tuple");
        };
        let scm = items
            .first()
            .and_then(Term::atom)
            .with_context(|| format!("line {line}: {name} names no SCM"))?;
        let mut entry = Locked {
            name: name.clone(),
            scm: scm.to_owned(),
            package: None,
            version: None,
            source: None,
            revision: None,
            git: vec![],
            managers: vec![],
            dependencies: vec![],
            line,
        };
        match scm {
            // {:hex, package, version, inner checksum, managers, dependencies, repository, outer checksum}; older
            // lockfiles end earlier.
            "hex" => {
                let package = items
                    .get(1)
                    .and_then(Term::atom)
                    .with_context(|| format!("line {line}: {name} names no Hex package"))?;
                entry.package = (package != name).then(|| package.to_owned());
                entry.version = Some(
                    items
                        .get(2)
                        .and_then(Term::string)
                        .with_context(|| format!("line {line}: {name} has no version"))?
                        .to_owned(),
                );
                entry.managers = atoms(items.get(4));
                if let Some(Term::List(dependencies)) = items.get(5) {
                    entry.dependencies = dependencies.iter().filter_map(dependency).collect();
                }
                entry.source = Some(items.get(6).and_then(Term::string).unwrap_or("hexpm").to_owned());
            }
            // {:git, url, commit, options}
            "git" => {
                entry.source = items.get(1).and_then(Term::string).map(|url| format!("git+{url}"));
                entry.revision = items.get(2).and_then(Term::string).map(str::to_owned);
                for option in ["branch", "tag", "ref"] {
                    if let Some(value) = items.get(3).and_then(|options| options.get(option)).and_then(Term::string) {
                        entry.git.push((option.to_owned(), value.to_owned()));
                    }
                }
            }
            _ => {}
        }
        locked.push(entry);
    }
    Ok(locked)
}

/// What `mix.exs` declares: the application, an umbrella's `apps_path`, and its
/// dependencies when they are a literal list (`None` when they can't be read).
#[derive(Debug, Default)]
pub(crate) struct Manifest {
    pub app: Option<String>,
    pub version: Option<String>,
    pub apps_path: Option<String>,
    pub dependencies: Option<Vec<Dependency>>,
}

/// The list a function body starting at `from` returns directly (`do [`, `, do: [`), if one parses.
fn list_after(text: &str, from: usize) -> Option<Term> {
    let open = from + text[from..].find('[')?;
    let between: String = text[from..open].chars().filter(|c| !c.is_whitespace()).collect();
    let between = between.strip_prefix("()").unwrap_or(&between);
    if between != "do" && between != ",do:" {
        return None;
    }
    let mut parser = Parser::new(text, open);
    let list = parser.value().ok().filter(|term| matches!(term, Term::List(_)))?;
    // The function returns the list itself: nothing follows it on its line but `end`.
    let after = text[parser.at..].split('\n').next().unwrap_or_default().trim();
    (after.is_empty() || after == "end" || after.starts_with('#')).then_some(list)
}

/// Where `def name` or `defp name` starts, as a whole word.
fn definition(text: &str, name: &str) -> Option<usize> {
    ["defp ", "def "].iter().find_map(|keyword| {
        let pattern = format!("{keyword}{name}");
        text.match_indices(&pattern).find_map(|(at, _)| {
            let before_ok = at == 0 || text[..at].ends_with(|c: char| c.is_whitespace());
            let after = &text[at + pattern.len()..];
            let after_ok = after.starts_with(|c: char| !(c.is_alphanumeric() || c == '_' || c == '?' || c == '!'));
            (before_ok && after_ok).then_some(at + pattern.len())
        })
    })
}

pub(crate) fn manifest(text: &str) -> Manifest {
    let mut manifest = Manifest::default();
    let Some(project) = definition(text, "project").and_then(|at| list_after(text, at)) else {
        return manifest;
    };
    manifest.app = project.get("app").and_then(Term::atom).map(str::to_owned);
    manifest.version = project.get("version").and_then(Term::string).map(str::to_owned);
    manifest.apps_path = project.get("apps_path").and_then(Term::string).map(str::to_owned);
    let list = match project.get("deps") {
        Some(list @ Term::List(_)) => Some(list.clone()),
        // `deps: deps()`: the function's literal list.
        Some(Term::Expression(call)) => {
            let name: String = call.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            definition(text, &name).and_then(|at| list_after(text, at))
        }
        // No deps: Mix reads none.
        None => Some(Term::List(vec![])),
        _ => None,
    };
    if let Some(Term::List(items)) = list {
        manifest.dependencies = Some(items.iter().filter_map(dependency).collect());
    }
    manifest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_phoenix_mix_exs_without_running_it() {
        let manifest = manifest(
            r#"defmodule Shop.MixProject do
  use Mix.Project

  def project do
    [
      app: :shop,
      version: "0.1.0",
      elixir: "~> 1.14",
      elixirc_paths: elixirc_paths(Mix.env()),
      start_permanent: Mix.env() == :prod,
      aliases: aliases(),
      deps: deps()
    ]
  end

  defp elixirc_paths(:test), do: ["lib", "test/support"]
  defp elixirc_paths(_), do: ["lib"]

  # Type `mix help deps` for examples and options.
  defp deps do
    [
      {:phoenix, "~> 1.7.14"},
      {:phoenix_live_reload, "~> 1.2", only: :dev},
      {:esbuild, "~> 0.8", runtime: Mix.env() == :dev},
      {:heroicons,
       github: "tailwindlabs/heroicons",
       tag: "v2.1.1",
       sparse: "optimized",
       app: false,
       compile: false,
       depth: 1},
      {:floki, ">= 0.30.0", only: [:dev, :test]},
      {:shared, path: "../shared"}
    ]
  end

  defp deps_aliases, do: []
end
"#,
        );
        assert_eq!(manifest.app.as_deref(), Some("shop"));
        assert_eq!(manifest.version.as_deref(), Some("0.1.0"));
        let dependencies = manifest.dependencies.unwrap();
        let names: Vec<&str> = dependencies.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["phoenix", "phoenix_live_reload", "esbuild", "heroicons", "floki", "shared"]);
        assert_eq!(dependencies[1].only, ["dev"]);
        assert_eq!(dependencies[3].requirement, None);
        assert_eq!(dependencies[4].only, ["dev", "test"]);
        assert_eq!(dependencies[5].path.as_deref(), Some("../shared"));
    }

    #[test]
    fn deps_built_by_code_are_unreadable_not_empty() {
        let manifest = manifest("defmodule M do\n  def project, do: [app: :m, deps: deps()]\n  defp deps, do: base() ++ extra()\nend\n");
        assert_eq!(manifest.app.as_deref(), Some("m"));
        assert!(manifest.dependencies.is_none());
    }
}
