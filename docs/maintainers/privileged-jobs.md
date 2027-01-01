# Privileged jobs

A job that holds a credential runs no code from the repository. That means a
write token, an OIDC token (`id-token: write`) or an environment's secret. A job
with only read access runs the repository's code, and the privileged job acts on
what that job produced:

- publish-npm packs, then publishes the tarballs.
- publish-schemas stages, then uploads.
- move-major-tag decides which tag moves, then pushes it.
- release-approval writes the notes, then drafts the release.

The other publish jobs download the release's attested assets and check out
nothing.

Two kinds of privileged jobs still run code from a checkout, and are accepted:

- **dist's own jobs.** `plan`, `build-global-artifacts`, `host` and `announce`
  have `contents: write` and run only the pinned dist binary and `gh` over a
  checkout. They compile nothing.
- **The pull request comment.** The comment and image jobs of the pull request
  workflows have `pull-requests: write`, and the image job also has
  `contents: write`. They run the Action's own code (its `artifact`, `comment`
  and `publish` steps). That is the default branch's reviewed code, the Action
  as other repositories run it, and never a pull request's.

dist passes `secrets: inherit` to every workflow it calls, including
release-inputs and release-proof, which need no secret. dist 0.34.0 has no
setting to scope them (axodotdev/cargo-dist#2282), and `release.yml` is never
edited by hand. A called workflow can read a secret only where its own YAML
names one, and those two name none.
