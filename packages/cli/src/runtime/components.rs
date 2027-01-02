//! A definition's custom comparator and renderer files, read from its revision.

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use super::{
    MAX_RENDERER_BYTES, MAX_RULES_BYTES, RENDERER_FILES, Runner,
    definitions::definition_paths,
    revision::{Revision, safe_path},
};
use crate::{
    artifact,
    renderer_source::{Location, MAX_SOURCE_BYTES, Output, RendererSource, SOURCE_FILE},
};

/// The license notices a renderer's build writes beside its `index.html`.
const NOTICES_FILE: &str = "THIRD_PARTY_NOTICES.txt";

impl Runner {
    /// The comparator file of a definition's custom comparator (relative to its
    /// project), read from its revision.
    pub(super) fn comparator_bytes(&self, definition: &Value, program: &Revision) -> Result<Option<Vec<u8>>> {
        let Some(path) = artifact::custom_comparator(definition) else {
            return Ok(None);
        };
        let path = crate::project::resolve(path)?;
        self.comparator_file(&path, program).map(Some)
    }

    /// The repository's comparator file `path`, read from `program`.
    fn comparator_file(&self, path: &str, program: &Revision) -> Result<Vec<u8>> {
        ensure!(
            program.files.iter().any(|file| file == path),
            "Comparator file {path} does not exist in {}",
            program.repository["ref"]
        );
        ensure!(program.is_regular(path), "Comparator file {path} must be a regular file");
        self.read_file(program, path, MAX_RULES_BYTES)
    }

    /// The comparator files (`*.comparator.yaml`, `*.comparator.yml`, and a
    /// projection folder's `comparator.yaml`) at `reference`, sorted, so the
    /// Inspector can try any of them as a projection's comparator: the first 200.
    pub fn rules_files(&self, reference: &str) -> Result<Vec<String>> {
        let mut files = self.every_rules_file(reference)?;
        files.truncate(200);
        Ok(files)
    }

    /// Every comparator file at `reference`, sorted, as [`Runner::rules_files`] lists them, without its cap: for
    /// `projections test`, which runs every comparator test file.
    pub fn every_rules_file(&self, reference: &str) -> Result<Vec<String>> {
        let repository = self.repository_root()?;
        let patterns = [
            ":(glob)**/*.comparator.yaml",
            ":(glob)**/*.comparator.yml",
            ":(glob)**/.github/projections/*/comparator.yaml",
            ":(glob)**/.github/projections/*/comparator.yml",
            ":(glob)**/.projections/*/comparator.yaml",
            ":(glob)**/.projections/*/comparator.yml",
        ];
        let listed = if reference == "working-tree" {
            let mut arguments = vec!["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--"];
            arguments.extend(patterns);
            self.git(&repository, &arguments, None, 16 * 1024 * 1024)?
        } else {
            // `ls-tree` takes paths, not pathspec patterns: list and filter.
            let commit = self.resolve(&repository, reference)?;
            self.git(
                &repository,
                &["ls-tree", "-r", "-z", "--name-only", commit.as_str()],
                None,
                64 * 1024 * 1024,
            )?
        };
        let mut files: Vec<String> = std::str::from_utf8(&listed)?
            .split('\0')
            .filter(|name| crate::layout::is_listed_comparator(name))
            .filter(|name| safe_path(name).is_ok())
            .map(str::to_owned)
            .collect();
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// A comparator file at `reference` as a viewer runs it: `{"rules", "digest"}`,
    /// `rules` holding its bytes.
    pub fn rules_comparator(&self, path: &str, reference: &str) -> Result<Value> {
        safe_path(path)?;
        ensure!(
            projections_comparator_runtime::is_comparator_file(path),
            "{path} is not a comparator file (comparator.yaml, .comparator.yaml or .comparator.yml)"
        );
        let program = self.capture_paths(reference, Some(&[path.to_owned()]))?;
        let bytes = self.comparator_file(path, &program)?;
        let rules = artifact::load_comparator(path, &bytes)?;
        Ok(json!({"rules": artifact::base64(&bytes), "digest": rules.digest()}))
    }

    /// The comparator a viewer runs for a projection defined at `reference`:
    /// `{"default": true}`, or a comparator file's bytes (`rules`) and digest:
    /// the repository's, or the one a built-in comparator embeds.
    pub fn comparator(&self, id: &str, reference: &str) -> Result<Value> {
        let definitions = self.capture_paths(reference, Some(&definition_paths()))?;
        let definition = self.definition(&definitions, id)?;
        if let Some(builtin) = artifact::definition_builtin(&definition) {
            let rules = artifact::load_comparator(builtin.id, builtin.rules)?;
            return Ok(json!({"rules": artifact::base64(builtin.rules), "digest": rules.digest()}));
        }
        let Some(path) = artifact::custom_comparator(&definition) else {
            return Ok(json!({"default": true}));
        };
        let program = self.capture_paths(reference, Some(&[crate::project::resolve(path)?]))?;
        let bytes = self.comparator_bytes(&definition, &program)?.context("Missing comparator file")?;
        let rules = artifact::load_comparator(path, &bytes)?;
        Ok(json!({"rules": artifact::base64(&bytes), "digest": rules.digest()}))
    }

    /// Whether `definition`'s renderer needs explicit trust. A custom renderer, by package or bundle, is repository
    /// code, so, like an extractor that runs repository code, it runs only with `--trust`, whichever revision supplies
    /// it. This reads only the definition: deciding it runs no Git.
    pub fn renderer_requires_trust(definition: &Value) -> bool {
        crate::renderer_source::is_custom(definition)
    }

    /// One file of a projection's custom renderer (`index.html` or `renderer.json`), from the definition at
    /// `reference`. A bundle's, or a package's committed `output`, is read from that revision. A package's `build`
    /// output is read from the working tree, where its command builds it: another revision's isn't here.
    pub fn renderer_file(&self, id: &str, reference: &str, path: &str) -> Result<Vec<u8>> {
        ensure!(
            RENDERER_FILES.contains(&path),
            "Renderer bundles contain only index.html and renderer.json"
        );
        match self.renderer_output(id, reference)? {
            RendererOutput::Directory { directory, built } => {
                if built {
                    return self
                        .built_file(&directory, path)?
                        .with_context(|| format!("Renderer file {directory}/{path} does not exist: build the renderer"));
                }
                self.revision_renderer_file(reference, &directory, path)
            }
            RendererOutput::Document { file, manifest } => {
                if path == "renderer.json" {
                    return Ok(manifest);
                }
                self.revision_renderer_file(reference, "", &file)
            }
        }
    }

    /// The license notices beside a projection's custom renderer output (`THIRD_PARTY_NOTICES.txt`, which the
    /// renderer SDK's build writes), from the definition at `reference`; `None` when it has none, or is one document.
    pub fn renderer_notices(&self, id: &str, reference: &str) -> Result<Option<Vec<u8>>> {
        let definitions = self.capture_paths(reference, Some(&definition_paths()))?;
        let definition = self.definition(&definitions, id)?;
        if crate::renderer_source::location(&definition)?.is_none() {
            return Ok(None);
        }
        let RendererOutput::Directory { directory, built } = self.renderer_output(id, reference)? else {
            return Ok(None);
        };
        if built {
            return self.built_file(&directory, NOTICES_FILE);
        }
        let filename = crate::renderer_source::join(&directory, NOTICES_FILE);
        safe_path(&filename)?;
        let revision = self.capture_paths(reference, Some(std::slice::from_ref(&filename)))?;
        if !revision.files.iter().any(|file| file == &filename) || !revision.is_regular(&filename) {
            return Ok(None);
        }
        self.read_file(&revision, &filename, MAX_RENDERER_BYTES).map(Some)
    }

    /// The package `renderer.json` of a projection's custom renderer at `reference`, and its package; `None` for a
    /// bundle or a built-in renderer.
    pub fn renderer_source(&self, id: &str, reference: &str) -> Result<Option<(String, RendererSource)>> {
        let definitions = self.capture_paths(reference, Some(&definition_paths()))?;
        let definition = self.definition(&definitions, id)?;
        let Some(Location::Package(package)) = crate::renderer_source::location(&definition)? else {
            return Ok(None);
        };
        let filename = crate::renderer_source::join(&package, SOURCE_FILE);
        safe_path(&filename)?;
        let revision = self.capture_paths(reference, Some(std::slice::from_ref(&filename)))?;
        ensure!(
            revision.files.iter().any(|file| file == &filename) && revision.is_regular(&filename),
            "The renderer package {package} has no {SOURCE_FILE}: it gives the renderer's manifest and its output or build"
        );
        let bytes = self.read_file(&revision, &filename, MAX_SOURCE_BYTES)?;
        let source = crate::renderer_source::parse_bytes(&bytes).with_context(|| format!("{filename} is invalid"))?;
        Ok(Some((package, source)))
    }

    /// Where a projection's custom renderer output is at `reference`.
    fn renderer_output(&self, id: &str, reference: &str) -> Result<RendererOutput> {
        let definitions = self.capture_paths(reference, Some(&definition_paths()))?;
        let definition = self.definition(&definitions, id)?;
        let location =
            crate::renderer_source::location(&definition)?.with_context(|| format!("Projection {id} uses a built-in renderer"))?;
        let Location::Package(_) = location else {
            return Ok(RendererOutput::Directory {
                directory: location.path().to_owned(),
                built: false,
            });
        };
        let (package, source) = self.renderer_source(id, reference)?.context("Missing renderer source")?;
        let path = crate::renderer_source::join(&package, source.output_path());
        if let Some(build) = &source.build {
            ensure!(
                reference == "working-tree",
                "The renderer {package} is built by `{}`, and this revision's build isn't here: only the working tree's is built locally. View it with --remote to draw with its CI artifact's renderer, or check it out and build it",
                build.display()
            );
            return Ok(RendererOutput::Directory {
                directory: path,
                built: true,
            });
        }
        Ok(match source.output {
            Output::Directory(_) => RendererOutput::Directory {
                directory: path,
                built: false,
            },
            Output::Document(_) => RendererOutput::Document {
                file: path,
                manifest: source.manifest_bytes(),
            },
        })
    }

    /// A renderer file `directory`/`path` (repository-relative) at `reference`, read through Git as the revision has it.
    fn revision_renderer_file(&self, reference: &str, directory: &str, path: &str) -> Result<Vec<u8>> {
        let filename = crate::renderer_source::join(directory, path);
        safe_path(&filename)?;
        let revision = self.capture_paths(reference, Some(std::slice::from_ref(&filename)))?;
        if !revision.files.iter().any(|file| file == &filename) {
            // The working tree is what Git sees, so a bundle the repository ignores (a `dist/` rule) is missing there.
            if reference == "working-tree" {
                let root = self.repository_root()?;
                let ignored = self.git_text(&root, &["ls-files", "--others", "--ignored", "--exclude-standard", "--", &filename])?;
                ensure!(
                    ignored.is_empty(),
                    "Renderer file {filename} is ignored by Git, so the working tree doesn't include it: commit the output with the renderer's sources (re-include it, for example with `!dist/` in the renderer package's .gitignore), or have the package's renderer.json build it (`build: {{command, output}}`)"
                );
            }
            bail!("Renderer file {filename} does not exist");
        }
        ensure!(revision.is_regular(&filename), "Renderer files must be regular files");
        self.read_file(&revision, &filename, MAX_RENDERER_BYTES)
    }

    /// A file of a renderer's build output in the working tree, `directory`/`path` (repository-relative), whether Git
    /// ignores it or not; `None` when it isn't there. It must be a regular file inside the directory.
    fn built_file(&self, directory: &str, path: &str) -> Result<Option<Vec<u8>>> {
        let root = self.repository_root()?;
        let directory = root.join(directory);
        let Ok(canonical_directory) = directory.canonicalize() else {
            return Ok(None);
        };
        ensure!(
            canonical_directory.starts_with(root.canonicalize()?),
            "The renderer's output {} leaves the repository",
            directory.display()
        );
        let file = canonical_directory.join(path);
        let Ok(metadata) = std::fs::symlink_metadata(&file) else {
            return Ok(None);
        };
        ensure!(metadata.is_file(), "Renderer files must be regular files");
        ensure!(
            metadata.len() <= MAX_RENDERER_BYTES as u64,
            "Renderer file {} is larger than {MAX_RENDERER_BYTES} bytes",
            file.display()
        );
        std::fs::read(&file)
            .map(Some)
            .with_context(|| format!("Cannot read {}", file.display()))
    }
}

/// Where a custom renderer's output is.
enum RendererOutput {
    /// A directory holding `index.html` and `renderer.json`, repository-relative: committed (read through Git), or
    /// `built` in the working tree by its package's command.
    Directory { directory: String, built: bool },
    /// One HTML document, repository-relative, and the package's manifest.
    Document { file: String, manifest: Vec<u8> },
}
