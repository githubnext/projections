# Privileged jobs

A job that holds a credential runs no code from the repository. That means a
write token, an OIDC token (`id-token: write`) or an environment's secret. A job
with only read access runs the repository's code, and the privileged job acts on
what that job produced:

- publish-npm's `pack` job packs, then `publish` publishes the tarballs.
- publish-schemas' `stage` job stages, then `publish` uploads.
- move-major-tag's `decide` job decides which tag moves, then `move` pushes it.
- release-approval's `notes` job writes the notes, then `draft` drafts the
  release.
- schemas-pages' `build` job builds the site, then `deploy` deploys it.

The other publish jobs download the release's attested assets and check out
nothing, and tag-go-module's `tag` job creates the tag through the API, checking
out nothing either.

Each workflow that acts on a release tag first runs a `provenance` job
(`.github/actions/release-provenance`), which its privileged job needs: every
publish workflow, the Swift mirror, move-major-tag and tag-go-module. It has
only `contents: read` and `deployments: read`, and runs the tag's copy of
`tools/scripts/release-provenance.mjs` to check that the tag's commit is on the
default branch or a `release/*` branch and that the `release` environment
approved it. It catches release mistakes, not attacks: it runs from the tag's
own workflow files, so the environments' protection rules remain what guard a
publish. schemas-pages has no provenance job, because it builds on the default
branch from the published releases, not from a tag.

Three kinds of privileged jobs still run code from a checkout, and are accepted:

- **dist's own jobs.** `plan`, `build-global-artifacts`, `host` and `announce`
  have `contents: write` and run only the pinned dist binary and `gh` over a
  checkout. They compile nothing.
- **dist's native builds.** `build-local-artifacts` compiles the release with
  `id-token: write` and `attestations: write`, because dist attests what it
  builds (`github-attestations` in `dist-workspace.toml`). In dist 0.34.0,
  turning that off also drops the job's read-only `contents` permission and
  leaves it with the workflow's `contents: write`, which is worse. So it stays.
  release-approval attests the same assets again once a person approves the
  release. The publish jobs that download release assets (NuGet, PyPI, Hex,
  RubyGems, Packagist and the Swift mirror) verify that attestation, not dist's.
  npm and schema publishing build from the release's commit instead, and verify
  no attestation.
- **The pull request comment.** The comment and image jobs of the pull request
  workflows have `pull-requests: write`, and the image job also has
  `contents: write`. They run the Action's own code (its `artifact`, `comment`
  and `publish` steps). That is the default branch's reviewed code, the Action
  as other repositories run it, and never a pull request's.

dist passes `secrets: inherit` to every workflow it calls, including
release-inputs and release-proof, which need no secret. dist 0.34.0 has no
setting to scope them (axodotdev/cargo-dist#2282), and `release.yml` is never
edited by hand. So both workflows can read every secret the release can, through
their `secrets` context (`${{ toJSON(secrets) }}` would expose them all). Today
neither gives that context to any step, but that is a convention, not a
boundary. Review a change to either workflow as if it held every release secret.
A step that reads `secrets` there needs the same review as a privileged job.
