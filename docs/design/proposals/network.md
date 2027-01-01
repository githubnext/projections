# Proposal: no surprise network use

Status: **Adopted 2026-12-19
([0040](../../../.decisions/0040-no-surprise-network-use.md),
[0041](../../../.decisions/0041-ci-flag-becomes-remote.md)), and implemented for
[#1489](https://github.com/githubnext/projections/issues/1489):
[network use](../../runner/network.md) says how it works, and
[network call sites](../network-inventory.md) lists where each access is in the
code and which rule it falls under.** Two parts are deferred. A comparison that
needs an install fails without `--remote`, with a "hold the extractor fixed"
mode, rather than borrowing the working tree's packages labeled `approximate`;
that is [#1567](https://github.com/githubnext/projections/issues/1567). And
`dotnet-public-api` has no offline mode yet (`dotnet build --no-restore`), so
`--offline` refuses it, naming `snapshot`. (Before 0.17, repository code and
ecosystem tools ran only with `--trust`, as the audit below records; Projections
now runs projections as a test runner runs tests.) This records an audit of
every place Projections uses the network, directly or through a tool it runs,
and proposes one product-wide rule so that network use is never a surprise. It
was prompted by two decisions:

- interactive hosts (the viewer, VS Code, the Copilot canvas) would fetch the
  base side of a comparison from CI's published extractions by default when `gh`
  is signed in, while the CLI keeps it behind a flag;
- a local comparison pins each side to its own revision's extension, which means
  preparing a workspace for the base revision, and that can mean a package
  install.

Projections needs the network for some of what it does: reading what CI
published, reviewing a pull request, installing a revision's dependencies,
asking a cloud what a deployment would change. The goal isn't less network. The
goal is that nobody is surprised by it. Drawing a picture of a repository
doesn't sound like something that downloads anything, so when it does, the
person should have asked for it by name, been told as it happened, and been able
to turn it off.

## Recommendation

Adopt four rules, each checkable:

1. **Named, or obviously remote.** Every network access the CLI starts itself is
   part of a command that is remote by name (`pr`, `prepare`, the Pull request…
   choice), or sits behind a named flag or setting (`--remote`,
   `projections.remote`), which covers both CI's extractions and the packages
   the runner installs for a revision. The one exception is the fetches a
   partial clone makes anyway. Every such call goes through one gate in the CLI,
   which the process runner enforces, so the list can't grow by accident. The
   GitHub Action runs in CI and is remote by name.
2. **Running code isn't network.** A projection runs repository code and
   ecosystem tools. Network use by that code is declared separately: a
   definition's `execution.network`, which built-ins set for their modes that
   download or call a live service. `explore`, `doctor` and the host's
   projection list show it.
3. **Said as it happens, shown afterwards.** The CLI prints one line before each
   network access it starts. A result that came from the network says so where
   it is shown: "Base: CI run 4242 of owner/repo, downloaded just now", or "...,
   downloaded 18 Dec, from the cache".
4. **One switch turns it off.** `--offline` (and `PROJECTIONS_OFFLINE=1`, and a
   host setting that passes it) refuses every gated access with an error that
   names the switch, runs ecosystem tools in their offline modes, and refuses
   tools that have no offline mode and declare the network.

Rename `--ci` to `--remote`, keeping `--ci` as an alias for one minor release.
Keep `--artifact DIR`: it reads a local directory and is already offline.

CI checks it with an offline job that runs the CLI and extractor test suites
with only loopback available, a unit test that the gate refuses everything under
`--offline`, and a test that the process runner refuses network commands outside
the gate (see [Checking it in CI](#checking-it-in-ci)).

## What the audit found

Paths are relative to the repository root and correct at `ba0d263`. "Expected"
means the person asked for something that obviously needs the network.
"Surprising" means a person could reasonably not expect it.

### What Projections itself contacts

<!-- prettier-ignore -->
| # | Surface | Contacts | Trigger | Told when? | Offline | Class | Source |
|---|---|---|---|---|---|---|---|
| 1 | `--ci` on commands that extract, and on `serve` and `mcp` | GitHub's API through `gh` (the commit's Actions runs, their `projections` artifact, run metadata), `gh run download`, and `gh attestation verify` (Sigstore's trust roots) | Flag `--ci` (with `--ci-workflow FILE` choosing workflows) | Help text says "downloaded with gh". VS Code badges a result `From CI` with the run. The CLI prints a note only when a download fails and an imported copy is used. The viewer and the canvas show no source I could find | Fails with the `gh` error, up to 60 seconds per call. It never silently extracts locally instead. Downloads are cached per run, so a second offline use of the same run works | Expected for the CLI flag. Surprising if hosts turn it on by default without showing it | `packages/cli/src/commands/mod.rs:98-107`, `packages/cli/src/ci_artifacts/github.rs:165-177`, `:285`, `:331`, `:347-349`, `:396`, `packages/cli/src/ci_artifacts/mod.rs:160-190`, `packages/integrations/vscode/src/environment-model.ts:110-116` |
| 2 | `--artifact DIR` | Nothing (reads a local directory). With `--ci` too, it may also verify the attestation | Flag | Help text | Works | Expected | `packages/cli/src/commands/mod.rs:105-107` |
| 3 | `projections pr` (pull request review) | GitHub's API (`gh api repos/O/R/pulls/N`) and `git fetch` of the base and head commits into a temporary bare repository | The command | It's the command's purpose | Fails within its 60-second budget | Expected | `packages/cli/src/pull_request.rs:50-56`, `:118-145` |
| 4 | VS Code's Pull request… choice | `gh pr list` (50 open pull requests), then `git fetch origin` of the chosen head when it isn't local | Opening the picker, then choosing one | The picker says it lists open pull requests. The fetch isn't announced | The picker says why it can't list them | Expected | `packages/integrations/vscode/src/pickers.ts:110-125`, `packages/cli/src/history/pulls.rs:67-80`, `:120-145` |
| 5 | VS Code's Viewing view | `gh pr list --head <branch>` for the current branch's pull request | Automatic: each refresh of the view on a non-default branch, at most every five minutes per branch | Not told. Failures are swallowed | Fails silently, which is harmless | **Surprising**: a background GitHub call nobody asked for | `packages/integrations/vscode/src/viewing.ts:85-90`, `packages/integrations/vscode/src/viewing/pull-requests.ts:22-34`, `packages/integrations/vscode/src/constants.ts:243-244`, `packages/cli/src/history/pulls.rs:88-100` |
| 6 | Reading a revision in a partial clone (`git clone --filter`) | The clone's promisor remote: a batched `git fetch --filter=blob:none` of the blobs an extraction needs, and Git's own lazy fetches | Automatic, whenever an extraction reads a revision whose blobs aren't local | Not before. A timeout or failed fetch is reported, and `doctor` and `explore` describe the clone | The prefetch is best effort. A missing blob then fails as Git reports it | **Surprising**, although the person chose a partial clone | `packages/cli/src/runtime/partial.rs:1-5`, `:188-222`, `packages/cli/src/runtime/placement.rs:97`, `packages/cli/src/runtime/capture/materialize.rs:117` |
| 7 | The runner's own install of a revision's Node packages | The package registry, through `npm ci`, `pnpm install`, `yarn install` or `bun install` (scripts disabled, `--prefer-offline` where the tool has it) | Automatic under `--trust`: a toolchain extractor reading Node packages examines a commit in a workspace whose JavaScript lockfile differs from the working tree's, and the repository declares no prepare steps | Recorded as a prepare step and in the extraction's limitations. Not announced as a download | Falls back to borrowing the working tree's packages, marked approximate, with the install's error | **Surprising**: `compare A..B` doesn't sound like an install | `packages/cli/src/runtime/install.rs:1-8`, `:119-138`, `packages/cli/src/runtime/placement.rs:385-400` |
| 8 | Pinning each side to its own revision's extension (decided, not built) | The same registries as row 7, for the base revision's extension dependencies | Automatic for a local comparison whose sides' lockfiles differ | Not designed yet | Not designed yet | **Surprising** unless it follows the rule | `docs/design/local-execution.md` (prepare) |
| 9 | `projections prepare` and declared prepare steps | Whatever the steps run (`npm ci`, `dotnet restore` ...) | The command, or a toolchain extraction in a workspace, with `--trust` | Help says steps "may use the network" | Fails, naming the step and its log | Expected for the command. Borderline when a comparison runs steps implicitly | `packages/cli/src/commands/help/prepare.long-about.md:8`, `packages/cli/src/tools/catalog.rs:125`, `docs/design/local-execution.md` ("How prepare steps run") |
| 10 | Container isolation (`--container-image`) | Nothing: `--pull never` and `--network none` | Flag | Recorded as a limitation | Works | Expected, and the model for enforcement | `packages/cli/src/runtime/container.rs:1-3`, `:36`, `:142-145` |
| 11 | The GitHub Action and its `compare`, `comment` and `artifact` actions | GitHub releases (the CLI asset, its checksum and attestation bundle), Sigstore's trust roots, GitHub's API (runs, artifacts, comments, check annotations, code scanning), and artifact storage | Running in a workflow | The workflow file and the Action's log | Fails | Expected | `action.yml:174-209`, `packages/integrations/github-action/src/install.mjs:1-3`, `:157-205`, `packages/integrations/github-action/src/github.mjs:40`, `compare/action.yml:118`, `comment/action.yml:54-68` |
| 12 | Scaffolded renderer packages | The package depends on the renderer package as a GitHub release tarball, which the person's own `npm install` downloads | The person runs `npm install` | The scaffold says where it installs from and what to do without release access | `npm install` fails | Expected | `packages/cli/src/scaffold/package.rs:25-26`, `:150` |

### What repository code and ecosystem tools may contact

None of these run without `--trust`. All but the arbitrary-command extractors
are built-ins, and the guide's rule
([no network by default](../../guides/contribute-a-built-in-extractor.md#no-network-by-default))
covers them. `execution.network` reaches the extractor as
`capabilities.network`, but no extractor reads it, and outside container
isolation nothing enforces it. Every extraction says so: "Local execution is not
a sandbox; network and reproducibility declarations are descriptive, not
enforcement" (`packages/cli/src/runtime/document.rs:72-75`,
`packages/cli/src/runtime/extract.rs:269`,
`packages/extractors/sdk/src/context.rs:498-512`).

<!-- prettier-ignore -->
| # | Built-in | Contacts | Trigger | Told? | Offline | Class | Source |
|---|---|---|---|---|---|---|---|
| 13 | `azure-what-if` (`templateFile`) | Azure Resource Manager (`az deployment ... what-if`) | `--trust` and the input | The input says "requires --trust and an Azure CLI login" | Fails with `az`'s error. `whatIfJsonPath` reads a saved result instead | Expected from the input, but gated on trust, which says nothing about a live service | `packages/extractors/azure-what-if/src/lib.rs:31-34`, `packages/extractors/arm/src/native.rs:10-53` |
| 14 | `terraform-infrastructure` (`directory` mode) | Providers' cloud APIs (refresh), the state backend, and any provider or module not installed, through `terraform plan` | `--trust` and no saved plan | The input says "requires --trust". It doesn't say it contacts the cloud | Fails with Terraform's error. `planJsonPath` reads a saved plan | **Surprising**: the live-service rule `azure-what-if` follows isn't applied | `packages/extractors/terraform-infrastructure/src/lib.rs:29-30`, `packages/extractors/terraform-plan/src/native.rs:40-62` |
| 15 | `nuget-dependencies` (restore mode, the default) | NuGet feeds, through `dotnet restore` | `--trust`, unless `assetsPaths` names restored assets | Limitations say the assets were restored | Unreachable feeds (`NU1301`, `NU1801`) are reported per project | **Surprising** for a dependency picture | `packages/extractors/nuget/src/lib.rs:51-54`, `packages/extractors/nuget/src/restore.rs:128-160` |
| 16 | `dotnet-public-api`, `dotnet-di`, `efcore-schema` | NuGet feeds (`dotnet build` restores implicitly), and CDNs for LibMan libraries | `--trust` | `explore` reports a LibMan CDN as a network need. Restores aren't flagged | Fails with the build's restore error | **Surprising** | `packages/extractors/dotnet-support/src/lib.rs:228-236`, `packages/cli/src/explore/needs/network.rs:1-7` |
| 17 | `cargo-dependencies`, `rust-public-api` | The crates.io index and crates, through `cargo metadata` without `--offline` | `--trust` | A limitation when an unlocked manifest resolved "from the registry as it was at extraction time" | Fails, or resolves from what Cargo has cached | **Surprising** | `packages/extractors/cargo-packages/src/resolve.rs:20-30`, `:76-95`, `packages/extractors/rust-api/src/cargo.rs:119-126` |
| 18 | Go extractors (`go-public-api`, `go-request-flows` and the others using `go-support`) | The Go module proxy, for modules neither the runner's module cache nor the user's holds | `--trust` | `explore` reports "downloads modules" for some | Fails with Go's error. `GOTOOLCHAIN=local` already stops toolchain downloads | **Surprising** | `packages/extractors/go-support/src/lib.rs:88-97`, `:283-306`, `packages/extractors/sdk-go/goprogram/load.go:74` |
| 19 | `swift-public-api` | Package dependencies' Git remotes, through `swift package dump-symbol-graph` in a fresh build directory per run | `--trust` | No | Fails with SwiftPM's error | **Surprising**, and repeated on every run unless `scratchPath` is set | `packages/extractors/swift-api/src/lib.rs:238-270`, `packages/extractors/swift-public-api/src/lib.rs:31` |
| 20 | `swift-package-dependencies` (`dump-package`) | Possibly dependency remotes while SwiftPM evaluates the manifest | `--trust` and the input | The static parser's error points to this mode | Fails with SwiftPM's error | Borderline | `packages/extractors/swift-packages/src/packages.rs:142-174` |
| 21 | `spring-di` | Maven or Gradle repositories, while building the project and its classpath (no `--offline` or `-o`) | `--trust` | No | Fails with the build's error | **Surprising** | `packages/extractors/spring-beans/src/toolchain.rs:140-225` |
| 21a | `spring-di`, `dotnet-di`, `efcore-schema` (application startup) | Any database, broker or service the application's configuration names: `spring-di` runs the application's `main` and initializes every bean, and `dotnet-di` builds the application's host, which runs its startup code (in `Development` by default, with user secrets) | `--trust` | `spring-di`'s README warns that bean initialization can reach and write to a database or broker. `dotnet-di`'s says startup code runs | Depends on the application. Gradle's `--offline` and Maven's `-o` don't stop it | **Surprising**, and the only case that can write to a service | `packages/extractors/spring-beans/helper/projections/spring/Extractor.java:148-153`, `packages/extractors/spring-di/README.md:111-117`, `packages/extractors/dotnet-di/README.md:8-12` |
| 22 | `tetragon-policies` (`kustomize`) | Remote bases a kustomization names | `--trust` and the input | No | Fails with kustomize's error | Borderline | `packages/extractors/tetragon-policies/src/lib.rs:28-33` |
| 23 | `command-output`, `command-results`, `mcp-server`, `scip-file-references`, and custom extractors | Whatever the configured command does, including `npx -y` and `uvx`, which download packages | `--trust` and the definition | The inputs say they run a command | Depends on the command | Expected: the definition names the command. Undeclared network still shows nowhere | `packages/extractors/command-output/src/lib.rs:45`, `packages/extractors/mcp/src/session.rs:237-246`, `packages/extractors/scip/src/lib.rs:92-124` |
| 24 | `django-schema` and Python extractors that import the project | Whatever the project does on import (rarely the network) | `--trust` | No | Depends on the project | Borderline | `packages/extractors/django-schema/src/lib.rs:66-76` |

### What never touches the network

These are worth keeping as they are, and worth citing as the pattern:

- **Renderers.** Every renderer frame runs under `connect-src 'none'`,
  `img-src data: blob:` and `font-src data:` in every host, and the fonts are
  bundled (`packages/renderers/sdk/src/protocol/frame.ts:170-192`,
  `packages/host/inspector/src/fonts.ts:1-18`). No CDN, font or image is loaded
  from the network.
- **Images and HTML export.** The headless browser for `--image` uses an
  installed Chrome, downloads nothing, disables background networking and
  resolves nothing but loopback (`packages/cli/src/browser/mod.rs:2`,
  `packages/cli/src/browser/switches.rs:26-40`). An exported HTML file opens
  from `file://` with no network (`packages/cli/src/html_export.rs:2`).
- **Hosts.** The VS Code extension talks to `projections serve --stdio` with no
  port. The canvas and the viewer use loopback. Hosts never run `git`, `gh` or
  network requests themselves (`AGENTS.md`, "Local hosts", enforced by lint).
  The extension doesn't download the CLI.
- **No update checks, no telemetry.** Neither the CLI, the extension nor the
  canvas checks for updates or sends analytics (`docs/runner.md:15-16`).
  Chrome's own telemetry is switched off for images.
- **Built-ins that read files.** Most built-ins read files from the revision or
  Git's objects and run nothing. Several of the tool-running ones already refuse
  downloads: `RUSTUP_AUTO_INSTALL=0`, `GOTOOLCHAIN=local`, and .NET's workload
  repair disabled (`packages/extractors/dotnet-support/src/toolchain.rs:15-25`).

### Surprises, in short

1. **A background GitHub call in VS Code** (row 5). The Viewing view asks `gh`
   for the current branch's pull request on its own.
2. **Comparing two commits can install packages** (rows 7 and 8). With
   `--trust`, a differing lockfile makes the runner run `npm ci` or similar, and
   pinning each side's extension will make this more common.
3. **Trust stands in for network** (rows 13 to 21). Most tool-running built-ins
   can reach a registry, and two reach live cloud services, gated only by
   `--trust`, which reads as "run this code", not "go online". Terraform's live
   mode doesn't even say it contacts the cloud. And extractors that start the
   application (row 21a) reach whatever services it is configured for, which no
   ecosystem offline flag stops.
4. **`execution.network` is a label nobody reads.** It's in every request, but
   only container isolation acts on it.
5. **The docs promise more than the code keeps.** `docs/runner.md` says the CLI
   "only makes network requests when a command explicitly needs them". Rows 5 to
   7 aren't that.

## The rule

### 1. Named, or obviously remote

A network access that the CLI starts itself (a `gh` call, a `git fetch`, an
install the runner decides on) is allowed only:

- as the purpose of a command that is remote by name: `pr`, `prepare`, the Pull
  request… choice; or
- behind a named switch the person can see and change: `--remote` on the CLI,
  and `projections.remote` in hosts. It covers everything the CLI would go
  online for that it can't compute from this machine: CI's extractions, the
  current branch's pull request, and a revision's packages the runner installs.

The one exception is a partial clone. Git fetches the files such a clone lacks
whatever Projections does, because the person chose that kind of clone.
Projections only batches those fetches, and says so.

Every such access goes through one module in the CLI, say `network`, whose typed
helpers (`network::gh`, `network::git_fetch`, `network::install`) are the only
way to build those commands. Each checks `--remote` and `--offline`, prints the
line rule 3 asks for and records the access for provenance. Lint can't enforce
this alone: Clippy's `disallowed-methods` matches Rust paths, not the program a
generic process runner starts. So the shared process runner
(`packages/cli/src/runtime/process.rs`) refuses an argv whose program is `gh`,
or `git` with `fetch`, `clone`, `pull` or `ls-remote`, unless it carries a
permit that only the `network` module can construct.

The GitHub Action (row 11) is outside this gate. It runs in CI, which is remote
by name, and it downloads and verifies the CLI before there is a CLI to gate
anything. Its own steps keep their network use, which its workflow file and log
show. `PROJECTIONS_OFFLINE` doesn't apply to its bootstrap. The CLI it then runs
honours `--offline` like any other.

Applied to the inventory:

- **The base from CI (row 1).** Interactive hosts may default
  `projections.remote` to on when `gh` is signed in. That's a named setting with
  a visible default, so it isn't a surprise, provided rule 3 shows every result
  that came from it. The CLI keeps it opt-in.
- **The current branch's pull request (row 5)** moves behind
  `projections.remote`: with it off, the view doesn't ask.
- **Partial clones (row 6).** The prefetch goes through the gate, and its line
  names the remote ("Fetching 212 files of 3f2a1c from origin: this is a partial
  clone"). Under `--offline`, set `GIT_NO_LAZY_FETCH=1` and skip the prefetch,
  so a missing file fails saying the clone doesn't have it.
- **The runner's installs (rows 7 and 8).** These need `--remote`. A side that
  can't be pinned to its own revision's packages is never silently compared with
  someone else's (decided as D2 in
  [#1309](https://github.com/githubnext/projections/pull/1309)). Without
  `--remote`, a comparison that needs an install fails, naming the side, the
  cause (its lockfile differs and installing needs the network) and the
  remedies: pass `--remote` (or turn on `projections.remote`), or hold the
  extractor fixed. Interactive hosts offer "Hold the extractor fixed" as an
  explicit action. Today's fallback, which borrows the working tree's packages
  and marks the side approximate, goes away. With `--remote`, the install is
  announced and recorded ("Installing b41c0de's Node packages with npm ci (may
  download from your registry)"). Hosts that turn `projections.remote` on get
  faithful comparisons by default and show the install. Under `--offline`, the
  runner tries the package manager's offline mode, and when that fails, the
  comparison fails the same way, naming `--offline` as the cause.
- **Declared prepare steps (row 9)** are repository code: the repository wrote
  the step, as it writes an extractor's command. They fall under rule 2. They
  run as repository code, a comparison that runs them says so, and `--offline`
  runs them with the offline variables.

### 2. Running code isn't network

Running a projection runs repository code and ecosystem tools. Whether that code
needs the network is declared, so it can be shown and refused:

- A built-in declares, for the inputs it was given, whether it needs the network
  (a `network(inputs)` beside its `runs_tools(inputs)`): yes for
  `azure-what-if`'s `templateFile` and `terraform-infrastructure`'s `directory`
  modes, and for the restore and build modes in rows 15 to 21; no for their
  saved-result modes.
- A **live service** (rows 13 and 14) is a stronger case than a registry: it
  answers differently tomorrow, and it may need credentials. Such a mode should
  require `execution.network: true` in the definition itself, so the repository
  says so in review, and its input description says which service it contacts.
  This extends the guide's existing rule for `azure-what-if` to every live
  service, starting with Terraform.
- Registry downloads (rows 15 to 21) don't need the definition to opt in. A
  dependency picture needs the dependencies, and the person's own build would
  fetch them too. They are declared by the built-in, shown by `explore` and
  `doctor` as "may download from <registry>", and refused or run offline under
  `--offline`.
- Extractors that start the application (row 21a) reach whatever services its
  configuration names, and no ecosystem flag turns that off. They declare the
  network for every mode that starts the application, and `--offline` refuses
  those modes. Their input descriptions say that starting the application can
  reach, and write to, its services.
- Custom extractors and command extractors (row 23) declare `execution.network`
  themselves. Undeclared, nothing changes outside `--offline` (the runner can't
  stop native code), but under `--offline` the runner sets every ecosystem's
  offline variables (below), and container isolation enforces it.
- Extractors read `capabilities.network`: the SDK gets a `cx.network_allowed()`,
  and each tool-running built-in passes its tool's offline flag when it's false.

### 3. Said as it happens, shown afterwards

- The CLI writes one stderr line before each gated access: what, where, why. For
  example: "projections: downloading the base's extraction from CI run 4242 of
  owner/repo with gh". `--quiet` keeps these lines. They are the point.
- An extraction's `provenance.execution` already records `source: ci`, the run
  and whether it's official. Add `fetched`: when it was downloaded, and whether
  this run downloaded it or read it from the cache. Add `network`: the gated
  accesses and the declared needs that applied to the extraction.
- Every host shows a side that came from the network: "Base: CI run 4242 of
  owner/repo, downloaded just now" or "..., downloaded 18 Dec (cached)". VS Code
  already shows `From CI` with the run. The viewer and the canvas don't show the
  source yet. They should use the same words, from the CLI.

### 4. One switch turns it off

`--offline`, `PROJECTIONS_OFFLINE=1`, and a host setting
(`projections.network: "off"`) that hosts pass as `--offline`:

- refuse every gated access, failing with the reason and the switch: "The base
  isn't extracted locally, and getting CI's extraction needs the network, which
  --offline turns off";
- refuse definitions that declare `execution.network: true` before running them;
- run built-ins' tools offline where the tool has a mode for it
  (`CARGO_NET_OFFLINE=true`, `GOPROXY=off`, `npm_config_offline=true`, pnpm and
  Yarn's `--offline`, Gradle's `--offline`, Maven's `-o`,
  `dotnet build --no-restore`), and refuse a network-needing mode whose tool has
  none (a Terraform plan, an Azure what-if, starting the application), naming
  the saved-result input to use instead where there is one;
- set the same variables, and `GIT_NO_LAZY_FETCH=1`, for custom extractors and
  prepare steps, which is best effort outside a container.

A host shows the switch's state where it shows where results come from, so
someone offline sees why a side is missing rather than an error alone.

## Flags and settings

- **`--ci` becomes `--remote`.** What the person is choosing is whether
  Projections may go online for what it can't compute here, not something about
  CI. Besides CI's extractions, `--remote` covers the packages the runner
  installs for a revision (rule 1), which have nothing to do with CI. Keep
  `--ci` as a hidden alias for one minor release, with a deprecation note, and
  list the rename under behaviour changes.
- **`--ci-workflow FILE` keeps its name.** It names CI workflows, which is
  accurate, and it has effect only with `--remote`.
- **`--artifact DIR` stays.** It reads a local directory, so it's already
  offline and works under `--offline`. Its attestation check, which needs the
  network, runs only with `--remote`, as now.
- **Host settings:** `projections.remote` (on by default when `gh` is signed in,
  off otherwise) and `projections.network` (`"on"` or `"off"`). VS Code shows
  both in its settings. The viewer and the canvas take them from the CLI's
  per-user configuration, so one change covers every host.
- **Running code doesn't grant network access.** The runner's installs need
  `--remote`, and repository code's network use is declared (rule 2).

## Checking it in CI

- **An offline job.** On Linux, build first (which needs the network), then run
  the CLI and extractor test suites with only loopback available. The CLI's
  tests use local servers (the viewer's client, for one), so loopback must stay
  up. In a fresh network namespace it starts down: create it with
  `sudo unshare --net`, run `ip link set lo up`, then drop back to the runner's
  user. A container started with `--network none` has loopback up already. Tests
  that need the network say so with an explicit marker (Rust
  `#[ignore = "network"]`, a `network` tag in Node tests), and the job counts
  them, so the count can only go down on purpose. The guide's existing rule that
  a built-in's tests run offline becomes enforced rather than stated.
- **The gate.** A unit test runs each gated access with `--offline`, and without
  `--remote`, with a `gh` and `git` on `PATH` that fail the test if they are
  called. Another test hands the process runner a `gh` argv and a `git fetch`
  argv without a permit and expects both refused, so a call site that bypasses
  the `network` module fails when it runs.
- **Lint.** A repository rule in `tools check` flags the string literals `"gh"`
  and `"fetch"` in the CLI outside the `network` module and tests, so a bypass
  fails review before it runs (rule 1). A check fails when a built-in whose
  `programs(inputs)` names a tool doesn't also say whether those inputs need the
  network (rule 2).
- **A test per surprise.** VS Code with `projections.remote` off asks for no
  pull requests. A comparison that needs an install fails without `--remote`,
  installs nothing, and lists `--remote` and holding the extractor fixed as
  remedies. A partial clone under `--offline` sets `GIT_NO_LAZY_FETCH`.

## Not decided here

- Whether the runner should ever sandbox native extractors' network (Linux
  network namespaces, macOS `sandbox-exec`) when they don't declare it. This
  proposal stops at declaring, showing and the offline switch, and leaves
  enforcement to container isolation.
- The words hosts use for a cached download, beyond the examples above.
- Fixing `docs/runner.md`'s claim. That should land with the gate, when it
  becomes true.
