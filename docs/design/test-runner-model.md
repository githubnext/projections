# The test-runner model

Status: **adopted** for 0.17, rolling out in a series of pull requests. The
principle is
[0204](../../.decisions/0204-projections-run-like-a-test-runner.md).

Projections runs a repository's projections as a test runner runs its tests:
whether to run them at all is the host's choice.

Separately, for auditing: Projections' own code starts programs only through one
place per language, so a run lists what our code started. What those programs
start in turn, and what a third-party extension or library starts internally, is
invisible to it.

## Why

Projections has always been a test runner at heart
([0204](../../.decisions/0204-projections-run-like-a-test-runner.md)): the most
definitive answers come from a project's own tools and code. Until now, though,
it also offered an untrusted mode. Without `--trust`, it promised to read the
repository as data and run nothing the repository supplies, with `--trust`
turning on custom extractors, toolchain-based built-ins, custom renderers and
scripts.

That promise is the part we're dropping, for three reasons:

- **It can't be kept with confidence.** Projections starts real programs even
  for built-ins that only read files: an ecosystem's runtime, Git, a browser.
  What a program does, and what it reads before it does it, depends on the
  machine it runs on, not on Projections. A boundary that depends on every
  runtime and tool behaving as we expect, in 10 SDK languages, is not one we can
  stand behind.
- **Most real use needs the flag anyway.** Custom extractors and renderers,
  which `init` leads with, always needed `--trust`, and so did more than a third
  of the built-ins for some of their inputs. Most of this repository's own
  projections need it. A switch that most people turn on to get anything useful
  isn't a safety feature, just a hurdle.
- **The hosts already decide.** No test runner has a trust flag: you decide
  whether to run a repository's tests. The places Projections runs have the same
  decision built in: VS Code's Workspace Trust, the Copilot app's repository
  trust, and a CI workflow's permissions for pull requests.

## What changes

| Where                                 | Before                                                 | With the test-runner model                                                                                                                                                                                                                                 |
| ------------------------------------- | ------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| CLI                                   | Repository code ran only with `--trust`                | Runs a repository's projections. `--trust` is accepted and ignored, then removed ([`.deprecations.yaml`](../../.deprecations.yaml)).                                                                                                                       |
| `list` / `explore` JSON               | `requiresTrust`, `rendererRequiresTrust`               | Always `false`, and deprecated. The v0 schemas require them, so v0 documents keep them until v1. `TRUST_REQUIRED` is no longer emitted.                                                                                                                    |
| Custom renderers and Starlark scripts | Only with `--trust`                                    | Always. A renderer still runs in its sandboxed frame.                                                                                                                                                                                                      |
| Extractor SDKs                        | `require_trust`, `trusted`, per-input `requires_trust` | Deprecated. `programs(inputs)` stays: `doctor` lists what a projection's inputs will start.                                                                                                                                                                |
| GitHub Action                         | `trust` input                                          | Deprecated and ignored. Run Projections on pull requests as you run their tests: on `pull_request`, with read-only `permissions`, no secrets and `persist-credentials: false`. The Action won't project a pull request's code under `pull_request_target`. |
| VS Code                               | Restricted Mode ran built-ins without trust            | Restricted Mode runs no extraction. It still opens artifacts, and offers to trust the workspace.                                                                                                                                                           |
| Copilot canvas, `mcp`                 | Without `--trust` unless relaunched with it            | Follow the host's own trust: the Copilot app's repository trust, or the agent's approvals.                                                                                                                                                                 |
| `projections pr`                      | Reviewed a pull request without trust                  | Deprecated, and removed in 0.19.0. Until then it fetches the pull request's head and compares it as `compare` does, and says so. Use `git fetch origin pull/N/head` and `projections compare main...FETCH_HEAD --all`.                                     |

What stays exactly as it is:

- **The renderer sandbox.** A renderer runs in a sandboxed frame whose content
  security policy grants no origin, whoever wrote it
  ([renderer trust](renderer-trust.md)). It keeps the limits
  [security](../guides/security.md) records: WebRTC reaches the network in both
  browsers, and a `preconnect` hint opens a connection in WebKit, so a renderer
  can still leak the data it was handed.
- **The network gate.** Trust was never network permission
  ([0214](../../.decisions/0214-network-never-a-surprise.md)): every network
  access Projections' own code starts is still named, announced and switched off
  by `--offline`. The code a projection runs isn't behind that gate: `--offline`
  asks its tools to stay offline, which a tool that ignores it doesn't, as a
  test that reaches the network would. A
  [container](../runner/environments.md#optional-container-isolation) is what
  takes its network away.
- **A comparison's definition.** A comparison still uses the base revision's
  definition, so a pull request can't rewrite how its own diff is explained.
- **Hosted views never extract**
  ([0201](../../.decisions/0201-extraction-on-owners-compute.md)), and a CI job
  projects only the commit it checked out
  ([0203](../../.decisions/0203-ci-job-projects-own-commit.md)).

## What our code started

Running code is special even when we can't promise anything about it.
Projections' own code starts programs only through one place per language, so a
run lists what our code started:

- **One chokepoint per language.** In the CLI, that's its runner. In each
  extractor SDK, it's its tool API (`Context::tool` in Rust, and the equivalent
  in each SDK).
- **A list of what our code started.** For each program our code started, it
  records the program as it was resolved, why it was started, the directory it
  ran in and how it ended. An SDK reports what it started with its result, and
  the runner merges that with its own list. `--verbose` prints the list, and the
  run's log keeps it.
- **A lint keeps our code in the chokepoint.** Clippy's `disallowed-methods` and
  `check:processes`, modeled on [`check:network`](network-inventory.md), flag a
  process start outside the chokepoint in our own code, in every language
  Projections ships.

This is only about our own code. What a listed program starts in turn is
invisible to it, and so is whatever a third-party extension or library starts
internally, including an extractor you write that doesn't use the SDK's tool
API. The list is an audit trail of our code, not an account of everything a run
starts, and it isn't a boundary.

## Migration

Everything removed is deprecated first, with its entry in
[`.deprecations.yaml`](../../.deprecations.yaml) (deprecated in 0.17.0, removed
in 0.19.0):

- the `--trust` flag on every command;
- the Action's `trust` input;
- each SDK's trust API;
- `projections pr`.

`requiresTrust` and `rendererRequiresTrust` are different: the `list` and
`explore` v0 schemas require them, and schemas evolve additively
([0212](../../.decisions/0212-schemas-evolve-additively.md)), so v0 documents
keep writing them, always `false`, and they go only with v1
(`packages/schemas/removed-in-v1.json`).

Workflows and scripts that pass `--trust` keep working, and print a note that
it's no longer needed.

## Pull requests belong to hosts

A pull request isn't a Projections primitive. The core knows Git, not any forge
([0230](../../.decisions/0230-core-knows-git-not-forges.md)), so pull requests,
CI artifacts and forge APIs belong in hosts and adapters. In 0.17,
`projections pr` is deprecated. It no longer reviews without running code: it
does what this recipe does, and says so:

```sh
git fetch origin pull/42/head
projections compare main...FETCH_HEAD --all
```

With `pr` running like any other command, untrusted mode has no remaining user,
and the code that served it is removed.
