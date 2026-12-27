---
description: "The core of container-images, public so a team composes its own Containerfile conventions on top"
---

# Containerfile

The core of the [`container-images`](../container-images/README.md) built-in,
public so a team can add its own conventions without forking it. The built-in is
its default composition:

```rust
projections_extractor_containerfile::collect(cx, defaults)
```

An extension is a custom extractor in Rust: the same composition with stages of
its own, run as an extractor process by `run`. It uses the
[Rust extractor SDK](../sdk/README.md). Add both from this repository at the
release of the Projections that runs it:

```toml
[dependencies]
projections-extractor-containerfile = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
projections-extractor-sdk = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
```

## The core

- **The reader** (`parse`) reads one file with
  [`tree-sitter-containerfile`](https://crates.io/crates/tree-sitter-containerfile)
  into a plain typed model (`Containerfile`): the `ARG`s before the first
  `FROM`, and each build stage with its `FROM` (image split into name, tag and
  digest), its instructions (keyword, line, flags, arguments, declared
  variables) and, for a `RUN`, the simple commands its shell would run, read
  with [`brush-parser`](https://crates.io/crates/brush-parser). Records and
  lists only, no handles or callbacks, so a stage (or a script) reads it without
  the parsers.
- **Variables** are expanded only from the defaults `ARG` and `ENV` declare in
  the file, scoped as the builder scopes them: a stage built on an earlier one
  (`FROM base`) starts with its `ENV`, along the chain, while each stage
  declares its own `ARG`s, and an `ENV` wins over an `ARG` of its name. One
  without a default stays as written (`${BASE}`), and an image reference lists
  it in `unresolved`. What one instruction's expansions give is at most
  `MAX_EXPANDED` (64 KiB), and what a whole file's add to their text at most
  `MAX_FILE_EXPANDED` (4 MiB), the `ENV` stages inherit included; past either,
  the instruction is skipped.
- **Nothing runs and nothing is fetched**: every stage is a pure function of the
  files read once by the loader (`collect`), and the extraction is `pure`.
- **Manifests are data**: `manifests::lookups` lists the base images pinned by a
  sha256 digest, and `manifests::gather` reads each with the reader it is given,
  the saved manifests (`inputs.manifestsPath`, read by the loader). It keeps a
  manifest only when the sha256 of its bytes is the pinned digest, bounded
  (`MAX_MANIFEST_BYTES`, `MAX_LAYERS`, `MAX_PLATFORMS`), and only its media
  type, layer count and sizes and platforms; one it can't use is a note naming
  the `FROM` line. The library runs no process and opens no connection.
- **`RUN` text is data**, as
  [decision 0055](../../../.decisions/0055-shell-text-as-data.md) allows: it is
  parsed only to report what it downloads and installs, never run. The shell
  parser is given at most 64 KiB nested at most 64 deep, a URL keeps no
  credentials, query or fragment, and a skipped `RUN` is named by its line,
  never quoted.

## Stages

The default composition, `defaults(&options)`, runs these stages in order. Each
is made by a public factory; the recognizers are pure functions in
`recognizers`, from a read file to `Fact`s, which `Image::add` turns into
entities and relationships.

| Stage                             | Factory            | Adds                                                                                                         |
| --------------------------------- | ------------------ | ------------------------------------------------------------------------------------------------------------ |
| `container-images/base-images`    | `base_images()`    | Each stage's base `image` and how it pins it, or `builds-on` an earlier stage                                |
| `container-images/copies`         | `copies()`         | `copies-from` for each `COPY --from` an earlier stage                                                        |
| `container-images/registries`     | `registries(list)` | `data.approvedRegistry` on each base image, when `inputs.approvedRegistries` names any                       |
| `container-images/manifests`      | `manifests()`      | `mediaType`, `layers`, `size` and `platforms` on each digest-pinned `builds-on`, with `inputs.manifestsPath` |
| `container-images/curl-downloads` | `curl_downloads()` | Files `RUN` downloads with `curl` or `wget`, and whether `sha256sum -c` checks them                          |
| `container-images/add-downloads`  | `add_downloads()`  | URLs `ADD` downloads, checked with `--checksum`                                                              |
| `container-images/apt-packages`   | `apt_packages()`   | Packages `apt-get install` installs, pinned with `=version` or not                                           |
| `container-images/apk-packages`   | `apk_packages()`   | Packages `apk add` installs, pinned or constrained, or not                                                   |

`recognizer(name, function)` makes a stage of any function of the same shape.

## Extending

A team that installs its tools with a script of its own, and takes its base
images from a mirror, adds a recognizer for the script and a rule for the
mirror, through the library alone. `tests/extend.rs` runs this composition:

```rust
use projections_extractor_containerfile::{
    At, Download, Fact, STAGE_CURL_DOWNLOADS, STAGE_REGISTRIES, Stage, defaults, recognizer, recognizers,
};
use serde_json::json;

fn main() -> std::process::ExitCode {
    // `RUN ./tools/install.sh <tool> <version> <sha256>` downloads a tool and checks it.
    let install_script = recognizer("install-script", |file| {
        let mut facts = vec![];
        for (stage, instruction) in recognizers::instructions(file) {
            for command in instruction.run.iter().flat_map(|pipeline| &pipeline.commands) {
                if let [script, tool, version, sum] = &command.words[..]
                    && script.ends_with("tools/install.sh")
                {
                    facts.push(Fact::Download(Download {
                        at: At::new(file, stage, instruction.line),
                        name: tool.clone(),
                        version: Some(version.clone()),
                        checked: true,
                        checksum: Some(format!("sha256:{sum}")),
                        via: "tools/install.sh".into(),
                        ..Download::default()
                    }));
                }
            }
        }
        facts
    });
    // A base image not on the mirror (inputs.approvedRegistries) is flagged in a field of the team's own.
    let mirror_rule = Stage::new("mirror-rule", |image| {
        for entity in image.of_kind("image") {
            let on_mirror = entity["data"]["approvedRegistry"] == true;
            entity["data"]["acme"] = json!({"offMirror": !on_mirror});
        }
        Ok(())
    });
    projections_extractor_containerfile::run(|options| {
        defaults(options)
            .after(STAGE_CURL_DOWNLOADS, [install_script])
            .after(STAGE_REGISTRIES, [mirror_rule])
    })
}
```

A stage of the team's own uses its own ID prefixes for any entity it adds, so it
can't collide with the built-in's (`stage:`, `image:`, `download:`, `package:`).

## Tests

```sh
npm run tools -- test projections-extractor-containerfile
```

`tests/read.rs` covers the reader and each recognizer over synthetic files,
`tests/extend.rs` is the conformance test above, and `tests/factories.rs` pins
the default composition and the inputs.
