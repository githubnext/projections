---
description: "The container-images built-in: build stages, base images and their pins, checked downloads and packages, from Containerfiles"
---

# Container images — `architecture/v0`

The build stages a repository's Containerfiles and Dockerfiles declare, the
images they start from and how each is pinned, the files they download and
whether a checksum checks them, and the packages they install. Everything it
extracts is the public [`containerfile`](../containerfile/README.md) library's
default composition, `collect(cx, defaults)`; this crate only describes it.

## Why it reads the source itself

The extractor guide prefers what an ecosystem's own tool produces. For a
Containerfile, no tool reports what the file pins without building the image, so
this built-in is a deliberate exception: it parses the file with the maintained
[`tree-sitter-containerfile`](https://crates.io/crates/tree-sitter-containerfile)
grammar, and each `RUN` with
[`brush-parser`](https://crates.io/crates/brush-parser), rather than a reader of
its own. What that misses is listed under **Limitations** on its
[docs page](../../../docs/builtins/extractors/container-images.md).

## Inputs

| Input                | Default                                     | Meaning                                              |
| -------------------- | ------------------------------------------- | ---------------------------------------------------- |
| `paths`              | `DEFAULT_PATHS` (Dockerfile, Containerfile) | Globs of the files to read                           |
| `exclude`            | none                                        | Globs of files to skip                               |
| `approvedRegistries` | none                                        | Registries base images may come from; marks the rest |
| `manifestsPath`      | none                                        | Folder of saved manifests (`sha256/<hex>`)           |

Each input builds a stage, or selects what the loader reads:
`approvedRegistries` is `registries(list)`; with `manifestsPath`, the loader
reads the saved manifests once, running and fetching nothing, and the
`manifests()` stage adds `mediaType`, `layers`, `size` and, for an index,
`platforms` to each digest-pinned `builds-on`. A manifest is used only when the
sha256 of its bytes is the pinned digest, and bounded to 4 MiB, 1024 layers and
256 platforms.

## What is extracted

| Kind       | ID prefix   | Example                                         |
| ---------- | ----------- | ----------------------------------------------- |
| `stage`    | `stage:`    | `stage:Dockerfile#build`                        |
| `image`    | `image:`    | `image:docker.io/library/node`                  |
| `download` | `download:` | `download:Dockerfile#runtime/caddy-linux-amd64` |
| `package`  | `package:`  | `package:Dockerfile#runtime/apt/curl`           |

A stage is named by its `AS` name in lower case. One without a name is named by
its role: `final` for the file's last stage, `for-<key>` for one a single later
stage copies from (`for-final`); else by its image's last name part (`alpine`,
then `alpine-2`). Keyed by role, it keeps its ID when a stage is added above it
or its base image changes. Relationships go from a stage: `builds-on` (its base
image, or an earlier stage), `copies-from`, `downloads` and `installs`.
Locations are evidence, never part of an ID.

## Extending

See the library's [Extending](../containerfile/README.md#extending): a team's
install-script recognizer and a registry-mirror rule composed on top of the
defaults.

## Tests

```sh
npm run tools -- test projections-extractor-container-images
npm run tools -- test projections-extractor-containerfile
```

`tests/output.rs` pins the extraction, failure and diagnostics for each fixture
and input (`PROJECTIONS_UPDATE_GOLDEN=1` rewrites them), checks that the Engine
accepts each extraction, and checks what changes between the `storefront`
fixture's two revisions. `tests/manifests.rs` reads the `manifests` fixture's
saved manifests.
