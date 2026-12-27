# Hex publishing

This guide explains how the Elixir extractor SDK's Hex package is packed,
attached to each release, and, once configured, published to hex.pm, and what
the owner sets up once before the first publish. See
[the Elixir extractor SDK](../../packages/extractors/sdk-elixir/README.md#installing)
for how a team adds it.

> [!IMPORTANT]
> **Publishing to hex.pm is inert until configured.** Until then, leave the
> workflow unconfigured (no `hex` environment and no `HEX_PUBLISHING` variable)
> so it only logs a notice. In the meantime, every GitHub release attaches the
> package, `githubnext_projections-<version>.tar`, with a `.sha256` checksum and
> the release's attestation, and teams add the SDK from the repository at the
> release's tag.

## The package

`githubnext_projections` is the SDK's Mix project,
`packages/extractors/sdk-elixir`: the files its `mix.exs` lists under `package`
(`lib/`, `mix.exs`, `.formatter.exs`, the README and the license), never its
tests, conformance driver or scripts. It depends on Elixir and OTP alone
([0087](../../.decisions/0087-elixir-sdk-elixir-and-otp-alone.md)), and has the
release version, in lockstep with the CLI: `@version` in `mix.exs`, which
`npm run tools -- version <version>` writes and `tools version --tag` checks
(see [releasing](releasing.md)).

`node packages/extractors/sdk-elixir/scripts/release-asset.mjs OUTPUT` packs it
in Hex's
[package tarball format](https://github.com/hexpm/specifications/blob/main/package_tarball.md)
with Node alone, as that specification recommends for reproducible tarballs:
files in order of name, every time 2000-01-01, owner 0, mode 0644, a gzip header
without a time or operating system, and metadata keys in order. Packing a commit
twice gives the same bytes. `mix hex.build` would need Hex installed, and writes
the files in the order the file system lists them.

## What checks it

`node packages/extractors/sdk-elixir/scripts/check-hex.mjs` packs the package
(or takes one with `--tar FILE`) and fails when:

- the tarball doesn't hold `VERSION` (3), `CHECKSUM`, `metadata.config` and
  `contents.tar.gz`, in that order, or `CHECKSUM` isn't their inner checksum;
- its metadata isn't `githubnext_projections` at the release version with no
  requirements, or the files it lists aren't exactly the files it holds and the
  files `mix.exs` lists;
- Hex, where it is installed, refuses the tarball or reads other metadata or
  files from it (in CI, Hex must be installed);
- a Mix project outside the repository that depends on the unpacked package
  alone (`path:`) doesn't build with every warning an error, or its extractor
  doesn't write the extraction for a request.

The `elixir` gate runs it on every change to the SDK.

## How a release attaches it

The release proof's `hex-package` job (`release-proof.yml`, a dist global
artifacts job) installs Elixir 1.16 on OTP 25, the SDK's floor, with Hex, checks
that every manifest carries the tag's version, packs the package into `release/`
and proves it with `check-hex.mjs --tar`. The `artifacts-hex-package` artifact
holds the tarball and its `.sha256`, and once a person approves the release,
release-approval attests them with every other asset and announce attaches them.

## How a release publishes

`.github/workflows/publish-hex.yml` runs as a dist post-announce job (listed
under `post-announce-jobs` in `dist-workspace.toml`), so nothing reaches hex.pm
before the release exists. hex.pm has no trusted publishing, so the job
publishes with an API key that only the `hex` environment holds. You can also
run it from the Actions tab, picking the release tag under **Use workflow from**
and passing the same tag as `tag`.

The publish job, in the `hex` environment:

1. **Downloads the release's package** and checks it: it matches its `.sha256`,
   and `gh attestation verify` finds the approval's attestation for it
   (`release-approval.yml` at the tag, in this repository). It never checks out
   or packs anything, so it publishes exactly what was approved.
2. **Asks hex.pm whether the version is published.** A version already there
   with the same checksum is left as it is, so rerunning is safe; one with other
   bytes is an error, and nothing is replaced.
3. **Publishes the tarball** to hex.pm's publish endpoint with `HEX_API_KEY`.
   Only this step sees the key.

Before any of this, once publishing is configured, the workflow checks the `hex`
environment as release-approval checks `release`: it must exist, require a
reviewer, and let only `v*.*.*` tags deploy, or nothing is published. Until
publishing is configured, the workflow logs a notice and exits cleanly.

## Set up

These steps are the owner's, once.

1. **Choose the owner.** Create, or pick, the hex.pm account or organization
   that will own `githubnext_projections`. The first publish registers the name
   to the key's owner.
2. **Create an API key** on hex.pm (Dashboard → Keys) with the `api:write`
   permission and nothing more, owned by that account.
3. **Create a GitHub environment named `hex`** under Settings → Environments,
   and protect it; both settings are required. Under **Deployment branches and
   tags**, choose **Selected branches and tags** and add one tag rule, `v*.*.*`,
   and nothing else. Under **Required reviewers**, add at least one person or
   team, who signs off before each publish. Add the key as the environment's
   secret `HEX_API_KEY`, never as a repository secret. The workflow checks the
   protection before it publishes and fails, publishing nothing, if the
   environment is missing or either setting differs: GitHub would create a
   missing environment unprotected, without the key.
4. **Turn the workflow on.** Set the repository variable `HEX_PUBLISHING` to
   `key` (Settings → Secrets and variables → Actions → Variables).
5. **Publish the current release.** From the Actions tab, run **Publish the Hex
   package** for the current release tag. Later releases publish on their own.

Once the package is on hex.pm, the SDK's README can tell teams to add
`{:githubnext_projections, "~> VERSION"}` instead of the repository.
