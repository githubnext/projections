# npm publishing

This guide explains how the npm packages, `@githubnext/projections-sdk` and
`@githubnext/projections-prisma`, are published to npm and what needs to be
configured before the first release goes out. See
[Packages](../contracts/packages.md) for what each package includes. Every npm
package a release attaches is listed in `NPM_PACKAGES`
(`packages/sdk/scripts/manifest.mjs`), in the order they publish: a package
after those it requires. `publish-npm.yml` publishes the same list, and
`packages/cli/test/release.test.mjs` holds the two to each other.

> [!IMPORTANT]
> **npm publishing awaits security approval.** Until approval comes through,
> leave the workflow unconfigured (no `npm` environment and no `NPM_PUBLISHING`
> variable) so it stays inactive. In the meantime, every GitHub release attaches
> the package tarballs (`githubnext-projections-sdk-<version>.tgz` and
> `githubnext-projections-prisma-<version>.tgz`) so renderers and extractors can
> install them by URL. The release proof job packs them with
> `node packages/sdk/scripts/release-asset.mjs`, verifies the SDK inside a
> renderer scaffolded by the release CLI and the Prisma extractor installed
> beside it, and uploads each alongside a `.sha256` checksum; they are attested
> with the other assets once the release is approved (see
> [Install @githubnext/projections-sdk](../guides/develop-a-renderer.md#install-githubnextprojections-sdk)
> and
> [the Prisma extractor](../../packages/extractors/prisma-typescript/README.md#use-it)).
> Once npm publishing is turned on, update
> `packages/cli/templates/renderer/package.json` so `projections init` points
> back to the npm version.

## How a release publishes

`.github/workflows/publish-npm.yml` runs as a dist post-announce job (listed
under `post-announce-jobs` in `dist-workspace.toml`), meaning it only fires
after the release workflow announces a release — the npm package never goes live
before the CLI release exists. The release workflow doesn't publish to npm
itself; it starts a separate **Publish npm package** run at the release tag so
npm only has to trust one workflow (see
[Why one workflow publishes](#why-one-workflow-publishes)). You can also run it
manually from the Actions tab by picking the release tag under **Use workflow
from** and passing that same tag as `tag`.

The workflow runs in two jobs, so no code from the release runs while a job
holds a credential. The **pack** job has only read access to the repository:

1. **Verify versions.** It checks that the tag is a valid release tag (like
   `v0.2.0` or `v0.3.0-beta.1`) and that every shipped manifest — including each
   package's `package.json` and `Cargo.toml` — matches it via
   `npm run tools -- version --tag <tag>`. Everything ships at one version,
   bumped together with `npm run tools -- version <version>` in the release
   commit (see [releasing](releasing.md)).
2. **Build and inspect the tarballs.** It builds the packages and runs
   `node packages/sdk/scripts/check-pack.mjs --contents` and
   `node packages/extractors/prisma-typescript/scripts/check-pack.mjs --contents`
   to confirm each tarball contains only built entries, declarations, styles,
   vendored data, and licenses, with no references to internal workspaces. CI
   runs the fuller checks on every change, scaffolding a renderer with
   `projections init --renderer custom`, installing the SDK's tarball, and
   verifying its build and checks pass, and running the Prisma extractor
   installed beside it.
3. **Pack.** `node packages/sdk/scripts/manifest.mjs strip <directory>...`
   strips devDependencies (such as the internal workspaces used to build the
   SDK) from each package's `package.json`, since npm takes the manifest in the
   tarball as registry metadata too. Then `npm pack --ignore-scripts` packs each
   package, and the job uploads the tarballs as the run's `npm-packages`
   artifact, with the order they publish in.

The **publish** job runs in the `npm` environment with `id-token: write`. It
checks out nothing: it installs the Node the pack job used, downloads the
tarballs and publishes them.

4. **Publish with provenance.** It checks that each tarball's `package.json` has
   the release's version, then publishes each package, the SDK first, to
   `https://registry.npmjs.org/` with
   [provenance](https://docs.npmjs.com/generating-provenance-statements), using
   the `latest` dist-tag for stable releases and `next` for prereleases. If a
   package's version is already on npm, the job leaves it alone, so rerunning is
   safe. The job calls `npm --ignore-scripts publish <tarball>` so lifecycle
   scripts won't run while npm holds a credential. With trusted publishing, the
   job leaves `NODE_AUTH_TOKEN` unset and doesn't write a token line to
   `.npmrc`, so npm authenticates using only the job's OIDC token. The Node
   version from `.node-version` ships npm 11.5.1 or later (required for trusted
   publishing), and the job fails if it doesn't.

Before any of this, once publishing is configured, the workflow checks the `npm`
environment as release-approval checks `release`: it must exist, require a
reviewer, and let only `v*.*.*` tags deploy, or nothing is published. Until
publishing is configured, the workflow logs a notice and exits cleanly.

## Why one workflow publishes

When one workflow calls another with `workflow_call`, npm's trusted publishing
checks the name of the workflow that started the run, not the one that runs
`npm publish`
([npm's trusted publishing guide](https://docs.npmjs.com/trusted-publishers#troubleshooting)).
If the release workflow published directly, npm would see `release.yml` on
releases and `publish-npm.yml` on manual runs, which would mean registering two
trusted publishers. Unvalidated trusted publisher configurations expire after 48
hours unless they publish something
([changelog](https://github.blog/changelog/2026-10-02-unvalidated-npm-trusted-publishing-configurations-now-expire/)),
so a `release.yml` registration could only be validated by cutting a release
within those two days.

To avoid that, the release workflow dispatches `publish-npm.yml` at the release
tag with `workflow_dispatch` (unlike most events, a dispatch sent with
`GITHUB_TOKEN` starts a new run) rather than publishing in its own run. Every
publish, automatic or manual, then runs as `publish-npm.yml`. npm only has to
trust that one workflow, and a manual run validates it. To send that dispatch,
the release workflow's call needs `actions: write`
(`github-custom-job-permissions` in `dist-workspace.toml`).

## Set up

Wait until npm publishing is approved before doing these steps. You need publish
rights in the `@githubnext` npm scope. Steps 1, 2 and 4 are per package: do each
for `@githubnext/projections-sdk` (`packages/sdk`) and for
`@githubnext/projections-prisma` (`packages/extractors/prisma-typescript`).

1. **Publish a placeholder version.** npm only lets you configure trusted
   publishing for packages that already exist, so start by publishing a minimal
   stub from an empty directory. npm will prompt for your two-factor code, and
   because the scope is org-owned, the first publish needs `--access public`:

   ```sh
   mkdir projections-npm-stub && cd projections-npm-stub
   cat > package.json <<'EOF'
   {
     "name": "@githubnext/projections-sdk",
     "version": "0.0.0",
     "description": "Placeholder that reserves the name. Install a release version instead.",
     "license": "MIT",
     "repository": {
       "type": "git",
       "url": "git+https://github.com/githubnext/projections.git",
       "directory": "packages/sdk"
     }
   }
   EOF
   npm publish --access public
   npm deprecate @githubnext/projections-sdk@0.0.0 "Placeholder. Install a release version instead."
   ```

   Do the same for `@githubnext/projections-prisma`, with its name and
   `"directory": "packages/extractors/prisma-typescript"`. The first real
   publish of each will become `latest`.

2. **Set the package's publishing access.** On npmjs.com, go to the package's
   **Settings → Publishing access**, select **Require two-factor authentication
   or a granular access token with bypass 2FA enabled** (npm's default; older
   pages call it "or automation tokens"), and save. Once the first trusted
   publish succeeds, you can switch to **Require two-factor authentication and
   disallow tokens** if you only plan to use trusted publishing. That setting
   doesn't affect trusted publishing, but it rules out the token method below.
3. **Create a GitHub environment named `npm`** under Settings → Environments,
   and protect it; both settings are required. Under **Deployment branches and
   tags**, choose **Selected branches and tags** and add one tag rule, `v*.*.*`,
   and nothing else. Under **Required reviewers**, add at least one person or
   team, who signs off before each publish. The workflow checks both before it
   publishes and fails, publishing nothing, if the environment is missing or
   either setting differs: GitHub would create a missing environment
   unprotected, and the trusted publisher names no branch, so without the tag
   rule a branch that edits the workflow could publish (or, with a token, read
   `NPM_TOKEN`).
4. **Register the trusted publisher.** On npmjs.com, go to the package's
   **Settings → Trusted publishing** and add a GitHub Actions publisher with
   these exact, case-sensitive values:
   - Organization or user: `githubnext`
   - Repository: `projections`
   - Workflow filename: `publish-npm.yml` (not `release.yml`; see
     [Why one workflow publishes](#why-one-workflow-publishes))
   - Environment name: `npm`
   - Allowed actions: include `npm publish`. npm allows staged publishing
     (`npm stage publish`) by default, but direct publishing is opt-in, and the
     workflow publishes directly.

   npm doesn't check these values when you save them, so double-check the
   spelling. Also check that `repository` in the package's `package.json` still
   points to this repository, since npm compares them.

5. **Turn the workflow on.** Set the repository variable `NPM_PUBLISHING` to
   `trusted` (Settings → Secrets and variables → Actions → Variables). No token
   is stored.
6. **Publish the current release within 48 hours.** From the Actions tab, run
   **Publish npm package**, choose the current release tag under **Use workflow
   from**, and enter that tag as `tag`. That first successful publish validates
   each package's trusted publisher. If you don't publish in time, the
   registration expires and you'll have to recreate it. Future releases publish
   on their own.

### Token publishing instead

If trusted publishing isn't an option, create a granular access token on
npmjs.com with read and write access to `@githubnext/projections-sdk` and
`@githubnext/projections-prisma` only. Store it as the `NPM_TOKEN` secret in the
`npm` environment, and set `NPM_PUBLISHING` to `token` because the gating job
can't read environment secrets. Only the token publish step sees the token.
Remember to rotate it before it expires.

Provenance ties every published version back to this repository, the exact
release workflow run, and the commit it was built from, and displays a badge on
the npm package page. Note that provenance requires a public repository.

## Check before the first release

- Run `npm run build && npm run check:pack --workspace packages/sdk` and
  `npm run check:pack --workspace packages/extractors/prisma-typescript` locally
  and verify they pass (each prints the tarball's file list).
- Confirm the `package` CI job passes on the release commit.
- Run `npm view @githubnext/projections-sdk` and
  `npm view @githubnext/projections-prisma` to verify the scope is reachable.
  Once setup is complete, a manual run of **Publish npm package** against an
  existing release tag should either publish or report that the version is
  already live.
