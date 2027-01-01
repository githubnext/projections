# Renderer trust

Status: implemented. Since 0.17 a custom renderer runs as the rest of a
repository's projections do, with no flag: Projections runs a repository's
projections as a test runner runs its tests, and the host decides whether to run
the repository at all. Before 0.17, custom renderers needed `--trust`. Earlier
still, an exception let a bundle run without it when it matched the default
branch's; this note also records why that exception was removed.

This is an internal design note, not user documentation. The user-facing rule is
in [the contract for running code](../contracts.md#running-code) and
[security architecture, renderers](../guides/security.md#renderers-run-in-sandboxed-frames).
File references are to this repository at the commit that made the change;
"before" references are to `0443c4e3`, the `main` it was based on.

## How custom renderers run now

### What a renderer can do

A renderer is a web page. Every host loads it in an iframe with
`sandbox="allow-scripts"` and nothing else, so it gets an opaque origin
(`packages/host/core/src/frame.ts`, the comment on the frame host). The CLI
serves every renderer file with `RENDERER_CSP`
(`packages/cli/src/service/assets/mod.rs:25`): `default-src 'none'`,
`connect-src 'none'`, `frame-src 'none'`, `form-action 'none'` and
`sandbox allow-scripts`. It can't read files, call APIs or fetch anything.

Two threats remain:

- **The data it draws.** A renderer receives the extraction or comparison it
  draws, which can describe private source code. The sandbox and CSP contain a
  renderer; they aren't a reason to run code nobody merged
  (`docs/guides/security.md`, "Renderers run in sandboxed frames", lists what
  browser tests measure). So a custom renderer is repository code, run where the
  repository's other code runs, and shared surfaces draw only merged code.
- **Misleading renderers.** A pull request could try to change how its changes
  are explained so a reviewer overlooks something important. That applies to a
  renderer as much as to an extractor: a renderer can draw a change as smaller
  than it is or leave it out. The mitigation is that hosts always label which
  renderer is active and keep the built-in table and text views available
  (`docs/models/domain-model.md`, "Host-owned fallbacks are always available").

### The rule

A custom renderer, by bundle or package, is repository code, and it runs
wherever the repository's projections run, on every revision: the same rule as
for a custom extractor or a built-in that runs the project's toolchain. Run
Projections only where you'd run that repository's tests. Whether to run it at
all is the host's choice: the CLI runs it with no flag, VS Code once the
workspace is trusted, and the Copilot canvas by the app's own repository trust.

`Runner::renderer_requires_trust` (`packages/cli/src/runtime/components.rs:115`)
still says whether a definition's renderer is custom. It reads only the
definition and runs no Git. `Runner::policy`
(`packages/cli/src/runtime/definitions.rs`) reports `rendererRequiresTrust` next
to `requiresTrust` for `projections list` and the Inspector's
`GET /api/definitions`; both are deprecated and always `false`.

Where each host draws a custom renderer:

| Host                                                    | How                                                                                                                                                                     |
| ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Inspector and viewer (`projections view`, `serve`)      | The service serves `/custom-renderers/…` at the revision asked for (`packages/cli/src/service/assets/bundles.rs`)                                                       |
| VS Code                                                 | A trusted workspace starts the repository's backend, which draws as the viewer does; in Restricted Mode the extension runs no local extraction and only opens artifacts |
| `show`/`compare --png`, `--html`, the `screenshot` tool | `document_renderer::from_repository` supplies the renderer from the revision's definition (`packages/cli/src/document_renderer.rs`)                                     |
| `check`'s renderer checks                               | They run the custom renderer, or are skipped with `--no-render` (`packages/cli/src/check/projection.rs`)                                                                |
| The Action's snapshots                                  | `show --from … --png` draws with the repository's renderer in the runner's own Chrome (`packages/integrations/github-action/src/snapshot.mjs`)                          |
| CI consumers and hosted views                           | Only the base branch's push run's renderer, from its verified artifact ([renderers from source](renderers-from-source.md))                                              |

Two paths don't read the repository's renderer at all:

- **A saved document with a built bundle the user picks.** The viewer and
  `show --from` can draw a saved document with a bundle from a projections
  folder (`--projections DIR`, or the folder beside `documents/`;
  `document_renderer::locate`, `packages/cli/src/document_renderer.rs`). The
  person names the folder, so that is the choice (`docs/design/agent-viewer.md`,
  "Same sandbox").
- **A document in document mode.** `serve --stdio --document FILE`, which VS
  Code's **Open Artifact…** uses for saved documents and CI's extractions,
  serves no repository renderer at all (`custom_renderers: false`,
  `packages/cli/src/commands/serve.rs`).

## The exception we removed

### How it worked

`renderer_requires_trust(definition, reference)` (before:
`packages/cli/src/runtime/components.rs:168`) let a bundle run without `--trust`
when its `index.html` and `renderer.json` were byte-identical to the bundle the
same projection declared at the merge base of the revision (`HEAD` for the
working tree) with `refs/remotes/origin/HEAD`. The reasoning, from its doc
comment: the repository's maintainers merged that renderer, and what it is given
comes from the same repository. Without `refs/remotes/origin/HEAD` every custom
renderer needed the flag.

To decide, for one definition it:

1. resolved `refs/remotes/origin/HEAD` and the revision, and ran
   `git merge-base` (`default_branch_merge_base`, before: line 191);
2. called `renderer_bundle_at` (before: line 147) for the revision and again for
   the merge base. Each call captured the definition directories
   (`capture_paths`, `packages/cli/src/runtime/capture/locate.rs:26`: for the
   working tree `git status`, then `git ls-files` for deleted, tracked and
   untracked files), parsed and validated every definition (`definition` →
   `scan`) to find this one, captured the bundle directory again, and read both
   files (`renderer_bundle`, before: line 112);
3. compared the sorted file lists.

Nothing was shared between the two calls, between definitions, or between
requests. `Runner::policy` (before: `definitions.rs:276`) did this for every
definition, eagerly, so `GET /api/definitions` and `projections list` paid it
for every custom-renderer projection on every call, whether or not anyone opened
it.

### What it cost

[#928](https://github.com/githubnext/projections/issues/928) measured
`GET /api/definitions?ref=working-tree` on Windows in a large .NET monorepo,
changing only the number of custom-renderer definitions: about 4 s with none,
about 20 s with one, and a 408 at the 30 s request limit (`REQUEST_TIMEOUT`,
`packages/cli/src/service/routes/mod.rs:29`) with three or six. Each Git process
took 0.1 to 0.4 s there, and one request ran 163 of them: about 100 per
custom-renderer definition.

On a synthetic macOS repository (one commit, 200 small files, `origin/HEAD` set,
N custom-renderer definitions, each with its own bundle, all byte-identical to
the default branch's; `serve --stdio`; the request's own Git processes counted
with a `git` wrapper on `PATH`; median of five requests):

| Custom renderers | Git processes before | Time before | Git processes after | Time after |
| ---------------- | -------------------- | ----------- | ------------------- | ---------- |
| 1                | 63                   | 1.09 s      | 19                  | 0.42 s     |
| 4                | 200                  | 5.34 s      | 19                  | 0.40 s     |
| 8                | 376                  | 7.47 s      | 19                  | 0.39 s     |

That is the working tree (`?ref=working-tree`); for `HEAD` it was 75, 232 and
439 processes before and 24 after. Before, each custom renderer added about 46
Git processes (52 for a commit); after, the count doesn't depend on them.
`listing_definitions_runs_no_git_per_custom_renderer` in
`packages/cli/tests/view.rs` holds that. These numbers are for listing only:
#928 also measured about 55 s to draw a fresh page with one custom renderer, of
which `/api/definitions` was 10 s, and the rest (`/api/pairs`, `/api/scenarios`,
the comparison job and two fetches of the renderer's `index.html`) is untouched
by this change.

## Why we simplified

- **One rule.** Extractors that ran repository code needed the flag on every
  revision, the default branch's included. Renderers had a second rule with its
  own vocabulary (merge base, `origin/HEAD`, byte identity of two files).
  Removing it left one rule for both, in the docs, the UI and the error
  messages; since 0.17 that rule is the test-runner model above.
- **Little value.** A projection with a custom extractor needed the flag anyway,
  and it covered its renderer too, so the exception only mattered for
  projections that pair a built-in, read-only extractor with a custom renderer.
  The project's owner judged those not key use cases.
- **It depended on state nobody sees.** Whether a renderer ran depended on local
  Git state: whether the checkout had `refs/remotes/origin/HEAD` (a `git clone`
  sets it, many CI checkouts don't), what `origin` was, and the merge base
  rather than the default branch's tip. The same projection could run its
  renderer on one machine and not another.
- **Cost.** The exception was the only reason listing definitions ran Git per
  definition (see above). Making it cheap would have meant a cache with its own
  invalidation, for a feature we weren't sure we wanted.

## Since 0.17

The test-runner model settled what the exception was for. Locally, a custom
renderer runs wherever the repository's projections run, so a projection that
pairs a read-only extractor with a custom renderer draws with its renderer on
every revision, the working tree included, with no flag and no Git per
definition.

Shared surfaces, where the person looking doesn't choose to run the repository,
draw only merged code: the pull request workflow's images and pages, and hosted
views, draw a custom renderer only from the base branch's push run's verified
artifact, never from a pull request's run, forks included
([renderers from source](renderers-from-source.md)). That is provenance from CI
rather than from local Git, established by GitHub (the run's event, branch,
repository and commit), which answers the objections above. Every surface labels
which renderer drew and keeps the built-in view one click away.

What stays from this change: deciding whether a renderer is custom reads only
the definition, and `GET /api/definitions` runs no Git per definition. Anything
that decides per renderer should do so lazily, when a projection's renderer is
about to be served, not for the whole list.
