# Renderer trust

Status: implemented. A custom renderer bundle always needs trust. This replaces
an exception that let a bundle run without trust when it matched the default
branch's.

This is an internal design note, not user documentation. The user-facing rule is
in [the trust contract](../contracts.md#trust) and
[security architecture, Layer 4](../guides/security.md#layer-4-renderers-run-in-sandboxed-frames).
File references are to this repository at the commit that made the change;
"before" references are to `0443c4e3`, the `main` it was based on.

## How renderer trust works now

### What a renderer can do

A renderer is a web page. Every host loads it in an iframe with
`sandbox="allow-scripts"` and nothing else, so it gets an opaque origin
(`packages/host/core/src/frame.ts`, the comment on the frame host). The CLI
serves every renderer file with `RENDERER_CSP`
(`packages/cli/src/service/assets/mod.rs:25`): `default-src 'none'`,
`connect-src 'none'`, `frame-src 'none'`, `form-action 'none'` and
`sandbox allow-scripts`. It can't read files, call APIs or fetch anything.

Two threats remain, both in the threat model (`docs/guides/security.md`, "Threat
model"):

- **Exfiltration by self-navigation.** A renderer receives the extraction or
  comparison it draws, which can describe private source code. Browsers don't
  let a sandbox or a CSP stop a frame navigating itself, so a hostile renderer
  can put the data in a URL and navigate there (`docs/guides/security.md`, Layer
  4; `docs/guides/how-it-works.md`, Trust). This is why choosing which renderer
  runs is a trust decision at all.
- **Misleading renderers.** The threat model's "manipulate how their changes are
  explained so a reviewer overlooks something important" applies to a renderer
  as much as to an extractor: a renderer can draw a change as smaller than it is
  or leave it out. The mitigation is that hosts always label which renderer is
  active and keep the built-in table and text views available
  (`docs/models/domain-model.md`, "Host-owned fallbacks are always available").

### The rule

A custom renderer bundle is repository code, so it runs only with trust, on
every revision. That is the same rule as for extractors: an extractor that runs
repository code needs `--trust` (`requires_trust` in
`packages/extractors/catalog/src/lib.rs:277`), and one grant covers the whole
session, both revisions included.

The decision reads only the definition: `Runner::renderer_requires_trust`
(`packages/cli/src/runtime/components.rs:106`) is true exactly when the
definition declares `renderer.bundle`. It runs no Git. `Runner::policy`
(`packages/cli/src/runtime/definitions.rs:278`) reports it as
`rendererRequiresTrust` next to the extractor's `requiresTrust`, for
`projections list` and for the Inspector's `GET /api/definitions`
(`packages/cli/src/service/repository/mod.rs:113`).

Without trust, every host draws with the built-in renderer for the extraction's
schema and says why:

| Host                                                    | Where it is enforced                                                                                                                                                                                                                   |
| ------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Inspector and viewer (`projections view`, `serve`)      | `/custom-renderers/…` answers 403 (`packages/cli/src/service/assets/bundles.rs:65`); the page withholds the renderer from `rendererRequiresTrust` (`packages/host/inspector/src/app/use-comparison.ts:120`, `page.tsx:329`)            |
| VS Code                                                 | A trusted workspace starts the backend with `--trust` (`packages/integrations/vscode/src/backend-sources.ts:54`, `runner.ts:159`); otherwise the same 403 and fallback                                                                 |
| `show`/`compare --png`, `--html`, the `screenshot` tool | `document_renderer::from_repository` withholds it (`packages/cli/src/document_renderer.rs:156`), called from `snapshot.rs:306` and `html_export.rs:98`; the screenshot tool passes the service's own trust (`tools/screenshot.rs:114`) |
| `check`'s renderer checks                               | They fail with "runs only with --trust" (`packages/cli/src/check/projection.rs:101`), or are skipped with `--no-render`                                                                                                                |
| The Action's snapshots                                  | `show --from … --png` gets `--trust` only with `trust: true` (`packages/integrations/github-action/src/snapshot.mjs:38`)                                                                                                               |

Two paths are outside this rule on purpose, and didn't change:

- **A saved document with a built bundle the user picks.** The viewer and
  `show --from` can draw a saved document with a bundle from a projections
  folder (`--projections DIR`, or the folder beside `documents/`;
  `document_renderer::locate`, `packages/cli/src/document_renderer.rs:71`). The
  person names the folder, so that is the choice (`docs/design/agent-viewer.md`,
  "Same sandbox").
- **A review document in document mode.** `serve --stdio --document FILE`, which
  VS Code's **Open Artifact…** uses for `projections pr` reviews, serves no
  repository renderer at all (`custom_renderers: false`,
  `packages/cli/src/commands/serve.rs:66`).

## The exception we removed

### How it worked

`renderer_requires_trust(definition, reference)` (before:
`packages/cli/src/runtime/components.rs:168`) let a bundle run without trust
when its `index.html` and `renderer.json` were byte-identical to the bundle the
same projection declared at the merge base of the revision (`HEAD` for the
working tree) with `refs/remotes/origin/HEAD`. The reasoning, from its doc
comment: the repository's maintainers merged that renderer, and what it is given
comes from the same repository. Without `refs/remotes/origin/HEAD` every custom
renderer needed trust.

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

- **One rule.** Extractors that run repository code need trust on every
  revision, the default branch's included. Renderers had a second rule with its
  own vocabulary (merge base, `origin/HEAD`, byte identity of two files). Now
  "repository code needs `--trust`" is the whole story for both, in the docs,
  the UI and the error messages.
- **Little value.** A projection with a custom extractor needs trust anyway, and
  one grant covers its renderer too, so the exception only mattered for
  projections that pair a built-in, read-only extractor with a custom renderer,
  and for surfaces that can't grant trust. The project's owner judged those not
  key use cases yet.
- **A subtle guarantee.** Whether a renderer ran depended on state the reader of
  a projection can't see:
  - `refs/remotes/origin/HEAD` is a local ref. `git clone` sets it; a checkout
    made with `git init` and `git fetch`, as CI checkouts often are, doesn't
    unless something runs `git remote set-head`; anyone can point it at any
    branch. The same projection could run its renderer on one machine and not
    another.
  - "The default branch" is the default branch of whatever `origin` is. In a
    clone of a fork, that is the fork owner's branch, so "merged by the
    maintainers" meant whoever controls that remote.
  - The comparison was with the merge base, not the default branch's tip, and
    only of the two served files, so a renderer the default branch had since
    replaced still qualified.
  - The working tree qualified too, and its extraction can include untracked
    files the default branch never saw.
- **Cost.** The exception was the only reason listing definitions ran Git per
  definition (see above). Making it cheap would have meant a cache with its own
  invalidation, for a feature we weren't sure we wanted.

## What we gave up

- **Images for fork pull requests without `trust: true`.** The Action renders
  snapshots of the projected commit with `show --from … --png`
  (`packages/integrations/github-action/src/snapshot.mjs:37`). A workflow that
  leaves `trust: false`, as it should for pull requests from forks
  (`docs/guides/security.md`, Layer 2), used to get the custom renderer when the
  checkout had `refs/remotes/origin/HEAD` and the pull request didn't touch the
  bundle. Now it always gets the built-in renderer for the schema, with a note.
  In practice the exception rarely applied there, because of the checkout point
  above.
- **`projections pr`.** It has no way to grant trust, by design
  (`docs/guides/security.md`, Layer 2; `docs/runner/pull-requests.md`). Its
  review opens in document mode, which already serves only built-in renderers
  (`serve.rs:66`), so nothing it does today changed. What we gave up is the easy
  path for a future review surface (images or a viewer for a review) to draw
  with the base's merged custom renderer without trust: that now needs one of
  the options below.
- **Read-only extractor plus custom renderer.** A projection like
  `{"extractor": "repository-map", "renderer": {"bundle": "ui"}}` used to need
  no trust at all on the default branch: the extractor reads files, and the
  renderer matched. Now the extraction and comparison still run without trust,
  but the viewer, VS Code, images and `check` show the built-in renderer until
  trust is granted. `packages/cli/tests/service/renderers.rs`
  (`custom_renderers_need_trust_on_every_revision`) shows the byte-identical
  default-branch bundle now answering 403.

## When to bring an exception back

Any of these would be a reason to revisit:

- People ask for custom-renderer images on fork pull requests, or for a hosted
  or `pr` review that draws with the repository's own renderer, and
  `trust: true` isn't acceptable to them.
- Organisations that won't trust workspaces (VS Code's Restricted Mode) but use
  projections with built-in extractors and custom renderers report the fallback
  as a blocker.
- A surface where the person can't grant trust becomes a main way to look at
  projections, for example a review page that draws a pull request's projections
  from CI artifacts ("Hosted views never load custom renderers from artifacts",
  `docs/guides/how-it-works.md`).

[Renderers from source, in artifacts and hosted views](renderers-from-source.md)
proposes such an exception for CI consumers and hosted views: the base branch's
push run supplies a renderer it built, and its `trust: true` is the grant.

## Options for the future

Whatever comes back should be decided lazily, when a projection's renderer is
about to be served, not for the whole list: `GET /api/definitions` should stay
free of Git per definition. The places to hook in are the two that already
withhold a renderer, `bundles.rs:65` and `document_renderer.rs:156`, plus
`check/projection.rs:101`.

### (a) Provenance: the definition comes from the default branch

Run a bundle without trust when its definition is read from a commit that is an
ancestor of the default branch: one
`git merge-base --is-ancestor <commit> <default>` per revision, cacheable for
the request.

- Cheap, and easy to explain: "renderers from commits already on the default
  branch run".
- Covers comparisons that use the base's definition, which is the default
  (`DefinitionSource::Base`; `docs/guides/security.md`, Layer 2), so a pull
  request's comparison draws with the base's renderer.
- Doesn't cover the working tree, or a pull request's merge commit, which is
  what the Action's snapshots draw. Snapshots would need to draw with the base's
  definition to benefit.
- Keeps the dependence on `refs/remotes/origin/HEAD` and on what `origin` is.

### (b) Identity: the bundle matches the default branch's

The old rule, made cheap: compare object IDs, not bytes, with
`git rev-parse <rev>:<bundle>/index.html` and `…/renderer.json` (or the bundle
directory's tree ID, which would also cover `THIRD_PARTY_NOTICES.txt`) at the
revision and at the merge base. For the working tree, hash the two files
in-process the way Git does (blob IDs) instead of capturing.

- Keeps the old behaviour, including the working tree and merge commits whose
  bundle didn't change.
- A few Git processes per opened projection, instead of about a hundred per
  listed one.
- `rendererRequiresTrust` in the list would then mean "may need trust", or would
  need a third value, and the Inspector would learn the answer from the bundle
  request.
- Keeps every subtlety listed under "A subtle guarantee".

### (c) A pinned or signed digest

Run a bundle without trust when its digest is on a list the person controls: a
user-level file, an Action input, or a signature checked against a key they
hold. The definition itself can't hold the pin, because a pull request can
change the bundle and the pin together.

- Works the same everywhere, forks and fresh checkouts included, with no Git.
- Explicit: the person decides which renderer builds they accept.
- Every rebuild of the renderer changes the digest, so someone has to update the
  pin, and we'd have to design where it lives and how it's reviewed.

### (d) Per-host policy

Make it configuration instead of a rule, for example an Action input that lets
CI run custom renderers without letting extractors run, or a CLI flag that
grants trust to renderers only. `--trust` already authorizes only the renderer
with `--from` and `--before-extraction` (`docs/runner/commands.md`, Images), so
a renderer-only grant has precedent.

- Simple, and the person who sets it understands it.
- Fits CI: a `pull_request` job from a fork already runs with no secrets and
  read-only permissions (`docs/guides/security.md`, Layer 2), so the remaining
  risk is the extraction data itself.
- Splits "trust" into two grants, which the docs, the UI and every host would
  have to present.

(a) or (d) are the cheapest to add. (b) is the closest to what we had. (c) is
the most robust and the most work.
