# Security architecture

Projections runs a repository's projections as a test runner runs its tests:
custom extractors, built-in extractors that run the project's toolchain or load
its installed packages, custom renderers and the commands that build them all
run with the rights of whoever runs Projections. So run it only where you'd run
that repository's tests. Whether to run it at all is the host's choice: your
shell, VS Code's Workspace Trust, the Copilot app's repository trust, or a CI
workflow's event and permissions.

Around that, Projections keeps what it shows honest and contained. Extractors
run only on your own compute, supervised. Comparators are data, interpreted in a
sandbox. Renderers draw in sandboxed frames. The network is used only when a
command or flag says so. CI artifacts are verified before they're shown, and
hosted views never run anything from a pull request.

## What runs, and where

Running a projection runs code, the same way running a test suite does, and the
code it runs is as trustworthy as the repository it comes from. Projections
doesn't sandbox it (a
[container](../runner/environments.md#optional-container-isolation) can): a
custom extractor, or a toolchain a built-in runs, reads what the user running it
can read. That's the same position as `npm test`, `cargo test` or `pytest`, and
the same answer applies: the decision is where you run it, not a switch inside
the runner.

<!-- prettier-ignore -->
| What | Runs |
|---|---|
| Built-in extractor that only reads files | Projections' own code, reading the revision as data |
| Custom extractor, or a built-in that runs your toolchain or loads packages installed in the repository | Repository code, with the rights of the user or job running it |
| A renderer package's `build.command` | Repository code, in the working tree |
| A definition's Starlark script | Repository code, composing a built-in's stages |
| Comparator file | Data, interpreted in a sandbox with no files, network, clock or randomness |
| Custom renderer, from any revision | Repository code, in a sandboxed frame |

Each host decides whether to run a repository's projections, as it decides
whether to run its tests or its build:

<!-- prettier-ignore -->
| Host | Runs a repository's projections |
|---|---|
| The CLI | Whenever you run it in that repository, as `npm test` does |
| VS Code | Only in a trusted workspace. In [Restricted Mode](../../packages/integrations/vscode/README.md#restricted-mode) it runs nothing and still opens artifacts and saved documents |
| The Copilot app's canvas | Only in sessions whose repository the Copilot app lets run code |
| An agent (`projections mcp`) | Wherever the agent's host starts the server ([agent tools](../runner/agent-tools.md)) |
| The GitHub Action | In the job that checked the commit out, after its own setup; on pull requests, as their tests run ([below](#pull-requests-in-ci)) |
| A hosted view | Never: it reads CI artifacts only |

A comparison runs both revisions' projections, so reviewing a pull request
locally runs its code, just as checking it out and running its tests would.
Fetch it as you would to run its tests, and compare:

```sh
git fetch origin pull/123/head
projections compare main...FETCH_HEAD
```

A comparison applies the **base** revision's definition to both sides unless
`--definition head` picks the head's, so a change can't rewrite how it's
explained. The `--trust` flag is deprecated and ignored; every command runs the
projections' code without it.

### Pull requests in CI

Run Projections on pull requests as you run their tests: on the `pull_request`
event (never `pull_request_target`), with read-only `permissions`, no secrets,
and a checkout with `persist-credentials: false`. That's how GitHub already runs
workflows for pull requests from forks, and if a job already runs a pull
request's tests, adding Projections to it changes nothing about what runs. The
Action refuses to project on `pull_request_target`, `workflow_run` and
`issue_comment`, which run with the base repository's token and secrets, and
says to use `pull_request` instead
([Pull requests](../setup/ci.md#pull-requests)).

## Extractors run on your compute

Extractors only ever run where you run Projections: locally through the CLI, or
in your repository's own workflow via the GitHub Action. They use the toolchain
your project already provides, never one Projections installs, and a hosted view
never runs them.

Projections doesn't download things onto your machine. You and your CI jobs
install your projects' toolchains and dependencies, as you would for a build;
Projections runs last, after them, and uses what's there. It downloads only what
you ask for by name, saying so as it does ([network use](../runner/network.md)):
its own CI artifacts (`--remote`,
[below](#artifacts-are-verified-before-theyre-shown)), the pull request the
deprecated `projections pr` fetches, and, with `--remote`, a commit's own Node
packages from your registry when its lockfiles differ from the working tree's
(scripts disabled). The browser it draws images with is one already installed. A
toolchain an extractor runs is repository code, not Projections: it may still
fetch what it's configured to, as it would in your own build, and `--offline`
runs it in its offline mode or refuses it.

Every extractor run is supervised. Projections materializes the exact Git
revision into a disposable directory rather than touching your checkout. It
launches the extractor directly from an argv array—never through a shell—with
only `PATH`, a fixed locale and time zone, and the environment variables
explicitly named in its definition. No `HOME`, tokens, or proxies are passed
through unless declared. A program is found on `PATH` as your shell finds it
([program search](../runner/program-search.md)).

The extractor and every child process it spawns are terminated together if it
hits its timeout (at most an hour), and its output size is capped. When you want
stronger isolation, you can run extractors inside a pinned container image with
no network access, a read-only filesystem, and dropped capabilities.

When an extractor fails, what others read (the CI artifact, pull request
comments, job summaries and annotations) says what failed and where: the
extractor's own summary, and its first error's file, line and code. What a tool
or the application said, which can quote a connection string or a value read
from configuration, stays in the run's log, with URL credentials removed, and
every failure says where that is: the CI job's log, or, on your own machine, a
file only you can read in your per-user cache
([the failure's log](../contracts/extractor-failure-log.md)).

Learn more: [the extractor process](../contracts/extractors.md#process),
[keep an extractor safe](extractor-safety.md) and
[container isolation](../runner/environments.md#optional-container-isolation).

## Comparators are data, interpreted in a sandbox

A comparator relates two extractions. Rather than running arbitrary code, a
custom comparator is a **comparator file** (`comparator.yaml` or
`<name>.comparator.yaml`) made of YAML declarations and CEL expressions. The
rules interpreter validates it on load and evaluates it under a deterministic
cost budget. Because CEL has no filesystem access, network, clock, randomness,
or unbounded loops, a comparator file can only compute a comparison from the two
extractions it receives, and because it is deterministic, anyone can rerun it to
verify a saved comparison. These same limits apply to files carried in CI
artifacts: they supply data, never an executable module. That's what lets a
hosted view compare extractions without running anything from the repository.

As defense in depth against bugs in the interpreter or its underlying CEL
implementation, the interpreter itself (`rules.wasm`, a WebAssembly module with
zero imports) always runs inside a sandbox:

- **In the CLI and on servers** (`projections-rules`, one process per check or
  comparison), it runs in [wasmi](https://github.com/wasmi-labs/wasmi), a
  WebAssembly interpreter capped at 10¹² fuel units, 256 MiB of memory (more for
  a large input, 24 bytes per input byte up to 4 GiB), and zero imports. Servers
  should also enforce a process deadline.
- **In browsers** (the Inspector and self-hosted views), it runs inside a
  dedicated Web Worker using the browser's WebAssembly engine, created for a
  single check or comparison and terminated immediately afterward. It is bounded
  by a wall-clock deadline (30 s by default) and the same memory cap. With zero
  imports, the module can't touch the network, the DOM, or storage, and the
  Worker shares no memory with the page—it only receives the comparator file and
  the two extractions.

Comparator files are the only supported form of custom comparator; no host runs
repository-supplied comparator modules or JavaScript. The built-in default
comparator, `default-comparator.wasm`, runs in the exact same sandbox.

Learn more: [comparator files](../contracts/comparisons.md#comparator-files) and
[custom comparators](../design/declarative-comparators.md#determinism-termination-and-cost).

## Renderers run in sandboxed frames

Every renderer is a web page loaded inside an iframe with
`sandbox="allow-scripts"` and a content security policy that grants no origin
and sets `connect-src 'none'`. It receives a single extraction or comparison to
draw, and it can't read local files, call APIs, or fetch network resources.

The frame limits what a renderer reaches; it doesn't make a renderer's code safe
to run anywhere. A custom renderer is repository code like a custom extractor,
and it runs where the host runs the repository's projections. The frame also
doesn't close every way out of the page, so a renderer could pass on the
extraction data it was handed. Browser tests
(`packages/cli/browser/sandbox-gaps.spec.ts`) check each surface's renderer
frame in Chromium and WebKit:

- **Navigating itself** to another site is refused: a frame's navigation is
  checked against its embedder's `frame-src`, which admits no remote origin. The
  viewer and the Inspector admit loopback origins, for a renderer's development
  server, so a renderer there can navigate to another local server. Navigating
  the page and opening windows are refused by the sandbox.
- **WebRTC** reaches the network in both browsers: no content security policy
  directive browsers ship governs it, and a STUN request leaves the frame.
- **Connection hints:** a `preconnect` link opens a connection in WebKit, not in
  Chromium. DNS prefetching isn't measured: a name lookup isn't observable from
  a browser test. Served renderer responses send `X-DNS-Prefetch-Control: off`
  for the browsers that honor it; the `--html` and pull request artifact pages'
  frames (`blob:` and `srcdoc` documents) get no response headers.

That's why shared surfaces draw only a renderer the repository merged: a pull
request workflow and a hosted view draw the custom renderer from the base
branch's push run, never one from the pull request
([below](#artifacts-are-verified-before-theyre-shown)).

When the CLI draws images or runs renderer checks, it starts a headless browser
with the browser's own sandbox on, which also isolates the renderer's process
from the machine. That browser uses no proxy and reaches no host but
`127.0.0.1`, an address included, and sends no WebRTC UDP, so a renderer's
WebRTC reaches nothing beyond it. Chrome won't start as root with it, so a root
container can turn it off explicitly with `--browser-no-sandbox`,
`PROJECTIONS_BROWSER_NO_SANDBOX=1`, or the Action's `browser-no-sandbox` input.
The CLI never does so on its own and warns when it's off. With it off, the frame
sandbox and content security policy above still apply, but a renderer that
exploits a browser bug reaches the machine with the rights of the user running
the CLI. Turn it off only where the container or virtual machine is itself the
isolation boundary.

Learn more: [the renderer frame protocol](../contracts/renderer-frames.md).

## Artifacts are verified before they're shown

When the Action uploads projections, it includes a manifest naming the
repository, workflow run, and commits, along with a SHA-256 digest for every
document. Before displaying anything, a hosted view confirms with GitHub that
the artifact came from the latest successful run for that exact head commit in
the same repository, and that a pull request's projected merge commit has that
head as its second parent.

Next, the view checks every file's digest and recomputes every extraction's
digest. When it compares extractions, it uses either the default comparator or
the comparator file named in the definition. The **base branch's push run**
supplies the file in its verified artifact. For v0 and v1, the view reads the
file at that commit instead. Because the **base** revision's comparator judges
the pull request, an author can't alter how their own PR is judged. If the PR
edits the comparator file, the view notes that and shows the head's comparison
only on request. Any mismatch in the manifest or archive rejects the entire
artifact, while a single document that fails its own checks is withheld and only
its projection is marked as failing verification.

Since artifact version 3, the producer also packages each projection's custom
renderer output, stored by digest. A renderer is code, so the pull request
workflow draws one only from the **base branch's push run**, whose manifest
records `trust: true`, as every run from Projections 0.17 does. It checks each
file against the base manifest's digests and sizes, draws in the browser's
sandbox ([above](#renderers-run-in-sandboxed-frames)), names the renderer in the
comment, and keeps the built-in renderer one click away. Nothing from the pull
request's own run draws, a fork's included; a pull request that changes the
renderer is drawn by the merged one, and the comment says the change draws once
it's merged.

Locally, the CLI applies the same digest, commit, and definition checks before
reusing CI extractions, and marks an extraction as official only when it is
authenticated as the repository's own CI output. Passing `--remote` downloads
only from a completed run of this repository's Projections workflow for a push
or a same-repository pull request—never from a fork PR, since a fork runs its
own workflow files and could upload arbitrary artifacts. Similarly, importing a
local artifact directory with `--artifact DIR` marks it official only if its
attestation verifies and points to such a run; otherwise it is labeled imported.

Learn more: [CI artifacts](../contracts/saved-documents.md#ci-artifacts) and
[CI artifacts as a source](../runner/caches.md#ci-artifacts-as-a-source).

## Hosted views run nothing from a pull request

A hosted view never runs extractors, collects extractions on demand or accepts
uploads, and comparator files from artifacts are data interpreted inside the
sandbox above. The only code it may draw is a repository's **merged** custom
renderer, by the same rule as the pull request workflow: its output from the
base branch's push run in the same repository, never a fork's, when that run's
manifest records `trust: true`. A hosted view that draws one:

- checks each renderer file's size and SHA-256 against the verified manifest;
- runs it in `<iframe sandbox="allow-scripts">`, never with `allow-same-origin`,
  under the renderer policy ([above](#renderers-run-in-sandboxed-frames)), from
  a page whose `frame-src` admits no remote origin. The renderer's document gets
  that policy as a response header, or from a sandboxed frame served with it: a
  `srcdoc` frame inherits its embedder's policy, so the view's own page never
  embeds the renderer's HTML directly;
- labels which renderer drew, and from which commit, and keeps the built-in
  renderer one click away.

Nothing from the pull request's own run draws. Without a merged renderer,
projections draw with the built-in renderer for their schema. Every read uses
the viewer's own read-only GitHub permissions and re-checks access on each
request, so a repository's projections are only visible to people who can
already read that repository.

Hosted views are separate services built on the published
[CI artifact contract](../contracts/saved-documents.md#ci-artifacts); none is
part of this repository.

## Your responsibilities

Each part still leaves a few operational decisions to the people who author
projections and run workflows or hosts:

<!-- prettier-ignore -->
| Surface | Author and operator responsibility |
|---|---|
| Where it runs | Run Projections only where you'd run the repository's tests. In CI, run it on pull requests on the plain `pull_request` event with no secrets, read-only permissions, and `persist-credentials: false`. |
| Extractor toolchain | Projections uses whatever toolchain is on `PATH` and never installs or pins one. Pin and review it as you would for a build, declare only the environment variables an extractor needs, and use [container isolation](../runner/environments.md#optional-container-isolation) when you want a boundary around a run. |
| Extractor code | An extractor you write or adopt reads the revision only through its SDK, starts programs from an argument list, reaches the network only when its definition says so, and shares only what it wrote to be shared: [keep an extractor safe](extractor-safety.md). |
| Comparators | Review edits to classification rules. Verify the base push artifact's file digest and use its rules, never the PR artifact's, for the default judgment. |
| Renderer sandbox | If you [embed Projections in your app](embedding.md#embedding-projections-in-your-own-app), serve renderer bundles with [the renderer response headers](host.md#serving-renderer-bundles) and never weaken the frame's sandbox or content security policy. Run a repository's custom renderers only where you run its projections, and on a shared surface only the merged one. |
| Artifact digests | Don't add or edit files inside a `projections` artifact after the Action uploads it—an unlisted file rejects the whole artifact, and a modified document fails verification. Any custom viewer you build should verify documents with the Engine's loader. |
| Hosted views | Grant a hosted view access only to repositories whose projections readers should be able to view. Artifacts expire according to your repository's retention settings. |
| Agent viewer link | The viewer listens only on loopback behind a URL token that is new every time a viewer starts ([agent viewer](../design/agent-viewer.md)). Treat that URL like a secret: anyone on the machine who has it can watch the repository's projections. Once shared, rotate it with `projections view stop --rotate`. |

## Component overview

```text
  pull request head ──▶ your CI runner (the Projections Action, on pull_request)
                          ├─ extractors: your toolchain, run as the job runs tests
                          └─ comparator files: interpreted in a wasmi sandbox
                                   │
                                   ▼
                        projections artifact: manifest, documents, SHA-256 each
                                   │
                                   ▼
                        a hosted view
                          ├─ verifies run, commits, digests and comparisons
                          ├─ runs nothing from the pull request
                          └─ renderers in sandboxed frames: built-in, or merged
```
