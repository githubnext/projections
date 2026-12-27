# Container images

This extractor reads the Containerfiles and Dockerfiles in a repository and
draws each build stage with what it is made from: the base image it starts from
and how that image is pinned, the files it downloads and whether a checksum
checks each one, and the packages it installs and whether they are pinned.
Compared across a pull request, it shows the supply-chain changes a one-line
Dockerfile diff hides: a base image that loses its digest, a tool whose version
moves (or whose checksum changes while its version doesn't), a check that
disappears, and a package added without a pin.

**It shows what the files declare, not a built image.** Nothing is built, pulled
or fetched, and it needs no `--trust`.

<!-- generated: facts -->

- ID: `container-images`
- Extraction schema:
  [`architecture/v0`](../../reference/schemas/architecture.md)
- Drawn by default with: [`architecture`](../renderers/graph.md)
- Needs `--trust`: No (`none`)
- Default timeout: 30 seconds (`execution.timeoutMs` 30000)
- Suggested when the repository has: `**/Dockerfile`, `**/Dockerfile.*`,
  `**/*.Dockerfile`, `**/*.dockerfile`, `**/Containerfile`, `**/Containerfile.*`

<!-- end generated: facts -->

## When to use it

Use it in a repository that builds container images from Containerfiles or
Dockerfiles, especially where dependency bots update base images and tool
versions. It answers what a reviewer asks of such a change: is the base image
still pinned by digest, which tool moved and is it still checked, did anything
start coming in unpinned.

It doesn't describe what runs in a cluster (see
[`kubernetes-resources`](kubernetes-resources.md)) or what an image contains
once built.

## What it reads

Every file the default globs (or `paths`) select, parsed with the
[`tree-sitter-containerfile`](https://crates.io/crates/tree-sitter-containerfile)
grammar, with each `RUN` read by a shell parser. Variables expand from the
defaults `ARG` and `ENV` declare in the file, as the builder scopes them: a
stage built on an earlier one (`FROM base`) starts with its `ENV`, along the
chain, while each stage declares its own `ARG`s, and an `ENV` wins over an `ARG`
of its name. An ignore file beside one (`Dockerfile.dockerignore`) is never
read, and when `exclude` leaves out every Containerfile the extraction is
absent, as it is for a revision without any.

<!-- prettier-ignore -->
| Entity | ID | What it says |
|---|---|---|
| `stage` | `stage:<file>#<name>` | A build stage: its file, position, name and platform, and whether it is the final one. One without an `AS` name is named by its role: `final` for the last stage, `for-<key>` for one a single later stage copies from, else by its image (`alpine`, `alpine-2`), so its ID survives a stage added above or a new base image. Names match in any case |
| `image` | `image:<registry>/<repository>` | An image stages start from: its registry (`docker.io` when none is named, or for `index.docker.io`) and repository (`library/node` for `node` or `docker.io/node`; other registries' as written), shared by the stages built on it. One whose registry a variable without a default decides (`${REG}/base`) is `image:<name>`, with `unresolvedRegistry` |
| `download` | `download:<file>#<stage>/<name>` | A file downloaded with `curl`, `wget` or `ADD`: URL (without credentials, query or fragment), version, whether a checksum is `checked`, and the `checksum` when the file states it |
| `package` | `package:<file>#<stage>/<manager>/<name>` | A package installed with `apt-get install` or `apk add`, and its `version` when pinned |

A stage `builds-on` its base image (or an earlier stage), `copies-from` the
stages its `COPY --from` names, `downloads` its files and `installs` its
packages. A `builds-on` an image says how the stage pins it: the reference as
written, its tag and digest, and `pin` (`digest`, `tag` or `none`), so a bumped
tag or a dropped digest is a change to that relationship.

### Layers and sizes

A base image pinned by digest can also show what its registry says it is made
of. Save each manifest under a folder of the repository as `sha256/<hex>`, its
exact bytes, as `crane manifest` writes it (an OCI image layout's `blobs` folder
is one), and set `manifestsPath` to the folder:

```sh
crane manifest registry.example.com/team/base@sha256:<hex> > .container-manifests/sha256/<hex>
```

Each such `builds-on` then shows the manifest's `mediaType`, its `layers` and
their compressed `size` in bytes; for an index (a multi-platform image) it shows
its `platforms`, and the layers of the one the stage's `--platform` names.
Reading saved manifests runs nothing, fetches nothing and needs no `--trust`. A
manifest is used only when the sha256 of its bytes is the digest the `FROM`
pins: one that isn't, or that is missing, is skipped with a warning naming the
`FROM` line, and nothing the registry wrote but those counts reaches the
extraction.

## Options

<!-- generated: inputs -->
<!-- prettier-ignore -->
| Input | Meaning |
|---|---|
| `approvedRegistries` | Array of registry hosts base images may come from (docker.io for images that name none); default none, which marks nothing. With it, each image's data.approvedRegistry says whether its registry is one of them; one whose registry a variable without a default decides never is. |
| `exclude` | Array of globs to skip. |
| `manifestsPath` | Folder of the revision holding the manifests of base images pinned by digest, each under sha256/ named by its digest's hex digits, with its exact bytes as crane manifest writes them (an OCI image layout's blobs folder is one); each stage's builds-on then shows its image's mediaType, layers, size and, for an index, platforms. A manifest whose sha256 isn't its digest is skipped with a warning. Reading them runs nothing and fetches nothing. |
| `paths` | Array of globs selecting the Containerfiles to read; default every Dockerfile, Dockerfile.*, *.Dockerfile, *.dockerfile, Containerfile and Containerfile.*. |

<!-- end generated: inputs -->

## What a comparison shows

- A stage's `builds-on` whose tag or digest changes, or whose `pin` drops from
  `digest` to `tag` or `none`, and a stage that moves to another image.
- A download whose version changes, whose checksum changes under the same
  version, or whose check is removed (`checked` turns false).
- Packages added or removed, and a pin added or dropped.
- With manifests, a base image whose layers or size change under a new digest.
- Stages added, removed or renamed (a rename shows as one removed and one
  added).

## Start from this definition

<!-- generated: definition -->

```json
{
  "extractor": "container-images",
  "id": "container-images",
  "renderer": "architecture",
  "title": "Container images"
}
```

<!-- end generated: definition -->

## Limitations

- It reads the files itself rather than asking a builder, because no builder
  reports what a Containerfile pins without building it. What BuildKit would
  resolve at build time doesn't show: build arguments passed with `--build-arg`,
  `ONBUILD` triggers of a base image, and what a base image already contains.
- Variables expand only from the defaults the file declares. One without a
  default reads as written (`${BASE}`) and is listed in `unresolved`.
- `RUN` commands inside `if`, `for`, `while` and `case` aren't read, and only
  the idioms the recognizers know are shown: `curl` and `wget` followed by
  `sha256sum -c` (or `sha512sum`, `shasum`), `ADD` of a URL, `apt-get install`
  and `apk add`. A team's own install script needs a recognizer of its own (see
  [Build your own](#build-your-own)).
- A `RUN` in exec form (`RUN ["curl", …]`) isn't read. A `RUN` after `SHELL` is
  read as `sh` reads it, so what PowerShell or `cmd` runs (`Invoke-WebRequest`,
  `curl.exe`) isn't shown.
- A checksum check is matched to a download by the path it names, resolved
  against the `WORKDIR` and the `cd`s before it, or to the only download in the
  same `RUN` when it names none. Where the two paths can't be told equal (a `cd`
  in a subshell, to `$HOME` or to a variable), the download isn't checked.
- A download is named by its file's name without version and extension, so
  renaming the file shows as one download removed and another added.
- Layers and sizes are shown only for a base image pinned by a sha256 digest
  whose manifest was found and whose bytes are that digest. One pinned by tag or
  not at all shows none, since a tag names different bytes tomorrow. They are
  what the manifest says, the compressed size of each layer added up, not the
  size of the image unpacked. A manifest of more than 4 MiB, more than 1024
  layers or 256 platforms is skipped with a warning.
- A `RUN` the shell parser can't read, longer than 64 KiB, or whose brackets
  nest more than 64 deep, is skipped, and so is an instruction whose variables
  expand past 64 KiB, or past 4 MiB added across its file. Skipped instructions
  and files are named by their line, never quoted, since a script may hold a
  secret ([decision 0055](../../../.decisions/0055-shell-text-as-data.md)).
- A file the grammar rejects is left out, and the rest are still read: a warning
  names the file and the first line rejected. Each thing skipped is a warning,
  which the saved extraction lists among its limitations.

## Related

- [`graph`](../renderers/graph.md) — draws this graph using its `architecture`
  presentation.
- [`kubernetes-resources`](kubernetes-resources.md) — the workloads that run
  these images.

## How it works

See the
[package README](../../../packages/extractors/container-images/README.md) and
the [library's README](../../../packages/extractors/containerfile/README.md).

## Build your own

Check the built-in options first: `paths` and `exclude` select files, and
`approvedRegistries` marks base images from other registries. To recognize your
own idiom, such as an install script that takes a tool's name, version and
checksum, or to add a rule of your own, compose a stage on top of this built-in
([Extending](../../../packages/extractors/containerfile/README.md#extending)).
