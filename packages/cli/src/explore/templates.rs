//! Scaffolding templates (a cookiecutter or Copier directory, a generator's `templates/`) describe projects that don't
//! exist yet: their placeholders (`{{ name }}`, `{% if %}`) are unrendered, so nothing in them can be extracted. Explore
//! leaves out a path with a placeholder in it, and every file in a directory whose manifest has one in its name.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;

/// Bytes of a manifest read for its name.
const HEAD: u64 = 64 * 1024;

/// Whether `text` holds an unrendered template placeholder: `{{` or `{%`, but not a GitHub Actions `${{` expression.
pub(super) fn placeholder(text: &str) -> bool {
    text.match_indices("{{")
        .chain(text.match_indices("{%"))
        .any(|(index, _)| !text[..index].ends_with('$'))
}

/// `files` (paths relative to `project`) without those in a scaffolding template: a path with a placeholder in it, or
/// a file under a directory whose `package.json`, `Cargo.toml`, `go.mod` or MSBuild project names its package with
/// one. A manifest at the root is never a template's, so a repository's own scripts can't hide it whole.
pub(super) fn without(project: &Path, files: Vec<String>) -> Vec<String> {
    let templates: BTreeSet<String> = files
        .iter()
        .filter(|file| file.contains('/') && templated(project, file))
        .filter_map(|file| file.rsplit_once('/').map(|(directory, _)| format!("{directory}/")))
        .collect();
    files
        .into_iter()
        .filter(|file| !placeholder(file) && !templates.iter().any(|directory| file.starts_with(directory.as_str())))
        .collect()
}

/// Whether the manifest `file` names its package, module or project with a placeholder.
fn templated(project: &Path, file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let msbuild = [".csproj", ".fsproj", ".vbproj"].iter().any(|extension| name.ends_with(extension));
    if !msbuild && !matches!(name, "package.json" | "Cargo.toml" | "go.mod") {
        return false;
    }
    let mut text = String::new();
    let Ok(opened) = std::fs::File::open(project.join(file)) else {
        return false;
    };
    if opened.take(HEAD).read_to_string(&mut text).is_err() {
        return false;
    }
    match name {
        "package.json" => serde_json::from_str::<serde_json::Value>(&text).map_or_else(
            // A manifest that isn't JSON because of its placeholders (`"private": {{ private }}`) is a template's too.
            |_| placeholder(&text),
            |manifest| {
                ["name", "version"]
                    .iter()
                    .any(|field| manifest[*field].as_str().is_some_and(placeholder))
            },
        ),
        // Its name, version or module line; MSBuild never uses braces.
        "Cargo.toml" | "go.mod" => text.lines().any(|line| {
            let line = line.trim_start();
            (line.starts_with("name") || line.starts_with("version") || line.starts_with("module")) && placeholder(line)
        }),
        _ => placeholder(&text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_directories_and_placeholder_paths_are_left_out() {
        assert!(placeholder("{{cookiecutter.project_slug}}/package.json"));
        assert!(placeholder("name = \"{% raw %}x\""));
        assert!(!placeholder("run: echo ${{ github.sha }}"));
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("package.json", r#"{"name": "repo", "scripts": {"new": "plop {{name}}"}}"#);
        write(
            "templates/lib/package.json",
            r#"{"name": "@acme/{{ name }}", "exports": "./src/index.ts"}"#,
        );
        write("templates/crate/Cargo.toml", "[package]\nname = \"{{crate_name}}\"\n");
        write(
            "templates/app/App.csproj",
            "<Project><PropertyGroup><RootNamespace>{{Name}}</RootNamespace></PropertyGroup></Project>",
        );
        write(
            "packages/sdk/package.json",
            r#"{"name": "@acme/sdk", "description": "renders {{ mustache }}"}"#,
        );
        let files: Vec<String> = [
            "package.json",
            "templates/lib/package.json",
            "templates/lib/tsconfig.json",
            "templates/lib/src/app.module.ts",
            "templates/crate/Cargo.toml",
            "templates/app/App.csproj",
            "{{cookiecutter.slug}}/go.mod",
            "packages/sdk/package.json",
            "packages/sdk/tsconfig.json",
        ]
        .map(str::to_owned)
        .into();
        assert_eq!(
            without(root.path(), files),
            ["package.json", "packages/sdk/package.json", "packages/sdk/tsconfig.json"]
        );
    }
}
