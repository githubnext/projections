---
description: "The revision's files as a sized directory tree (graph/v0)"
---

# Repository map — `graph/v0`

Maps the captured revision's tracked and untracked nonignored files as a
directory/file hierarchy, presented by the `file-packing` renderer: every file a
circle sized by its bytes, inside its folders' circles. `inputs.include` and
`inputs.exclude` are glob arrays (`*`, `**` and `?`); by default every file is
mapped. File entities record their `path` and `size` in bytes: the size of the
revision's blob (a symlink's is its target path), so the same revision always
maps the same way. With `inputs.lines: true` each text file also records `lines`
(binary files, with a NUL byte in their first 8,000 bytes as Git decides, record
none). Symlinks are represented without being followed, and directories carry no
size; renderers aggregate it. The state is limited to the definition's entity
limit, `execution.maxEntities` (50,000 by default); narrow larger repositories
with globs rather than relying on truncation.

Reading the file list executes nothing and does not require `--trust`.
`projections explore` does not propose it; adopt it with
`projections adopt repository-map`.

## Extending

A convention of your own, such as leaving out the code your generators write or
showing the team that owns each file, is a stage over the files the built-in
selects. The extension is a custom extractor: a small Rust program that runs the
[`repository-layout`](../repository-layout/README.md) library's `run` with the
default composition and your stage. It draws every directory and file the
built-in draws, under the same IDs, with what your stage changes:

```rust
use projections_extractor_repository_layout::{STAGE_FILES, Stage, defaults};

fn main() -> std::process::ExitCode {
    // The team's generators write under `generated/` directories, which aren't worth a place on the map.
    let without_generated = Stage::new("without-generated", |layout| {
        layout.files.retain(|file| !file.path.split('/').any(|segment| segment == "generated"));
        Ok(())
    });
    projections_extractor_repository_layout::run(|options| defaults(options).after(STAGE_FILES, [without_generated]))
}
```

```json
{
  "id": "repository-map",
  "extractor": {
    "command": ["cargo", "run", "--quiet", "--manifest-path", "tools/repository-map/Cargo.toml"],
    "sources": ["tools/repository-map"]
  },
  "renderer": "file-packing"
}
```

The [`repository-layout` README](../repository-layout/README.md) describes the
options and line counter, the stages and the complete example its extension
conformance test runs.

**Without Rust (experimental):** a convention can be a
[Starlark script](../../../docs/guides/starlark-modules.md#repository-map) the
CLI runs itself, with no toolchain or build. Its stage goes after the tree stage
and gets the shared graph context: it reads the directories and files, sets
values of its own, removes a file or a directory with everything in it, and
reports warnings. What the revision's files say (a file's path, size and lines)
stays as they say it, and only the tree stage draws what contains what. The
definition names the built-in and the script, and runs with `--trust`:

```python
load("@projections/repository-layout", "layout")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return layout.defaults(options).after(layout.TREE, stage("acme/owners", owners))

def owners(context):
    for file in context.entities(kind = "file"):
        if file["data"]["path"].startswith("web/"):
            context.value(file["id"], "owner", "storefront")
```

```json
{
  "id": "repository-map",
  "extractor": { "builtin": "repository-map", "script": ".github/projections/repository-map/extract.star" },
  "renderer": "file-packing"
}
```

[`tests/script.rs`](tests/script.rs) checks that a script's convention gives
exactly the extraction the same stage in Rust does.

## Tests

`tests/output.rs` pins the extraction (or failure) in `tests/fixtures/goldens`,
byte for byte: the CLI's own cases, every input in each valid and invalid form,
line counts (empty, unterminated, CRLF and binary files, and a NUL either side
of the 8,000 bytes sniffed), `.git` directories and deep nesting, symlinks, the
entity limit, listed files that are missing or leave the repository, which of
several errors a revision fails with (a path that leaves the repository, a file
that can't be read, the entity limit, file by file, and the file list before any
input), and an empty revision. After an intentional change, regenerate them with
`PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-repository-map`
and review the diff.
