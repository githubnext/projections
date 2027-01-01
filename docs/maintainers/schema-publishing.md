# Schema publishing

This guide explains how the JSON Schemas are published to
`https://schemas.projections.githubnext.com/`. See
[Versioning and publishing](../contracts.md#versioning-and-publishing) for the
URL structure and compatibility policy.

There are two ways to host them, with the same URLs:

- **GitHub Pages**, the current host. `.github/workflows/schemas-pages.yml`
  rebuilds the whole site from the release tags and deploys it.
- **Azure Blob Storage behind Front Door**, a future option.
  `.github/workflows/publish-schemas.yml` uploads each release's files to a
  storage account. It does nothing until its repository variables are set.
  Moving to it is a DNS change: point the name at Front Door instead of GitHub
  Pages.

## Replacing a field

Schemas evolve additively within a major version
([0212](../../.decisions/0212-schemas-evolve-additively.md)), so a field in a
published schema is replaced in three steps:

1. **Readers first.** Readers accept both the old and the new form, while
   writers keep writing the old one.
2. **Writers switch.** In a later release, writers write only the new form.
   Readers still accept the old one, which the schema marks `deprecated` and
   `packages/schemas/removed-in-v1.json` lists with its replacement and upgrade.
3. **The next major leaves it out.** Code for that version reads older documents
   through one upgrade step at its edge.

## GitHub Pages

### How a release publishes

`schemas-pages.yml` is a dist post-announce job (listed under
`post-announce-jobs` in `dist-workspace.toml`). Once a release is announced, it
starts itself on the default branch with `workflow_dispatch`, because the
`github-pages` environment only deploys from there. That run builds the site and
deploys it. To rebuild and deploy by hand, run it from the Actions tab or with:

```sh
gh workflow run schemas-pages.yml --ref main
```

The first deployment has no live site to compare with, so it has to say so: run
it with `-f bootstrap=true` once DNS is live. Until then, every run fails rather
than deploy without checking.

Every run builds the site from scratch with `packages/schemas/scripts/site.mjs`,
and runs never overlap, so an older site can't be deployed over a newer one.

1. **Every published release.** Each tag `vX.Y.Z` or `vX.Y.Z-<prerelease>` whose
   GitHub release is published (not a draft) contributes the schemas committed
   at that tag (`packages/schemas/schemas/`) as immutable snapshots at
   `<name>/v<major>/<release>.json`. The workflow lists those releases in
   `--releases`, because a tag is pushed before its release is proved and
   approved, and might never be. Each `<name>/v<major>.json` is that schema from
   the newest stable release that has it, so prereleases only add snapshots.
   Other tags, such as the major version tag `v0`, are ignored.
2. **Append-only by construction.** Since every file comes from a tag, a rebuild
   never changes a snapshot unless a tag moves. With `--live`, the build also
   reads the live site's `index.json`, which lists every file with its SHA-256,
   and fails if a published snapshot would change or disappear. `index.json`
   names the workflow run and attempt that built it (`--run`), which must be
   those of the latest successful `github-pages` deployment (`--deployed-run`,
   found with the Deployments and Jobs APIs). So a deployment always ships its
   own attempt's build: re-run every job of a failed run, not only the failed
   ones. The CDN caches `index.json` for up to ten minutes, so the build reads
   an older copy again every minute, for up to 13 minutes. Without a deployment,
   or if `index.json` can't be read, the build fails, unless `--bootstrap` says
   this is the first deployment.
3. **The same checks as a release.** Each tag's schemas pass the checks
   `publication.mjs` runs: every file is draft 2020-12 at its `$id` below the
   host, and every `$ref` resolves within the set. (Whether the files match the
   TypeBox sources was checked by CI when each tag was made.) Then every `$id`
   and `$ref` in the site, fragment included, must resolve in the site. The one
   exception is a prerelease's snapshots, which can name a schema or definition
   at its ID that only a stable release publishes there; the build notes those.
4. **Extras.** `index.html` lists each schema and its snapshots, `index.json`
   lists every file, `CNAME` holds the custom domain, and `.nojekyll` turns off
   Jekyll.

To see the site a run would deploy, build the schemas package and run the script
yourself (it needs every release tag, so `git fetch --tags` first):

```sh
npm run build --workspace @githubnext/projections-schemas
gh api --paginate repos/githubnext/projections/releases --jq '.[] | select(.draft | not) | .tag_name' > /tmp/releases.txt
node packages/schemas/scripts/site.mjs --out /tmp/schemas-site --releases /tmp/releases.txt
```

### Setup

- **Pages.** Under Settings → Pages, the source is **GitHub Actions** and the
  custom domain is `schemas.projections.githubnext.com`. Turn on **Enforce
  HTTPS** once GitHub has issued the certificate.
- **DNS.** A `CNAME schemas.projections.githubnext.com` record points to
  `githubnext.github.io`. Verifying the domain for the organization stops any
  other repository from claiming it.
- **Environment.** The `github-pages` environment allows deployments from the
  default branch only, which is why the release dispatches the workflow there
  instead of deploying from its tag.

### Verify

```sh
curl -sI -H 'Origin: https://vscode.dev' https://schemas.projections.githubnext.com/extraction/v0.json
```

You should see status `200`, `content-type: application/json`,
`access-control-allow-origin: *` and `cache-control: max-age=600`. GitHub Pages
sets those headers for every file, so a snapshot such as
`…/extraction/v0/0.2.0.json` has the same ten-minute cache, and validators and
editors accept `application/json` for schemas.

## Azure Blob Storage and Front Door

### How a release publishes

`.github/workflows/publish-schemas.yml` runs as a dist post-announce job (listed
under `post-announce-jobs` in `dist-workspace.toml`), right after the release
workflow announces a release. You can also run it manually from the Actions tab
— useful for republishing or for the initial publish right after provisioning —
by choosing the release tag under **Use workflow from** and passing it as `tag`.

The workflow runs three steps in two jobs, so no code from the release runs
while a job can get the `schemas` environment's OIDC token:

1. **Validate and stage the committed schemas.** A job with only read access to
   the repository runs `node packages/schemas/scripts/publication.mjs` (the same
   check `npm test` runs) to verify every `$id` and `$ref` points to the schemas
   host, every reference resolves, and the committed files match what the
   TypeBox sources generate. It stages the files to publish and uploads them as
   the run's `schemas` artifact.

The publish job, in the `schemas` environment, checks out nothing: it downloads
that artifact, signs in to Azure and uploads the files.

2. **Upload immutable snapshots.** Each schema is uploaded to
   `<name>/v<major>/<release>.json` with a one-year immutable cache header.
   Snapshots are never overwritten — if a snapshot already exists with different
   content, the job fails.
3. **Update the rolling major-version files.** For stable releases (any version
   without a prerelease suffix, such as `0.2.0`), it updates each
   `<name>/v<major>.json` with a five-minute cache header, but only when the
   release is the newest stable release. An older release published again, or
   one whose run finishes after a newer release's, leaves the newer release's
   files in place. That holds across CLI major versions too, since a schema's
   major version isn't the CLI's. A patch to an older CLI major publishes its
   snapshots only. Prereleases like `0.3.0-beta.1` only write snapshots.

The workflow never deletes blobs. Until the repository variables below are
configured, it simply logs a notice and exits cleanly.

### Provision

#### Azure

1. **Storage account.** Create a StorageV2 account (`Standard_LRS` is plenty)
   with
   [static website](https://learn.microsoft.com/azure/storage/blobs/storage-blob-static-website)
   hosting enabled. Releases upload to its `$web` container. Because a static
   website endpoint serves files anonymously even when public blob access is
   disabled, keep **Allow Blob anonymous access** off and disable shared key
   access.
2. **Front Door (Standard).** Create a profile and endpoint whose origin is the
   storage account's static website host
   (`<account>.z<N>.web.core.windows.net`), using HTTPS only. Enable caching
   with **Use origin cache-control headers** so each blob's `Cache-Control`
   header takes effect. Add a rule set on the route that overwrites these
   response headers:
   - `Access-Control-Allow-Origin: *`
   - `Cross-Origin-Resource-Policy: cross-origin`
   - `X-Content-Type-Options: nosniff`

   Content types come straight from the blobs (`application/schema+json`).

3. **Custom domain.** Attach `schemas.projections.githubnext.com` to the
   endpoint with a Front Door managed certificate.
4. **Publishing identity.** Create a Microsoft Entra app registration (or
   user-assigned managed identity) with a federated credential for GitHub
   Actions using issuer `https://token.actions.githubusercontent.com`, subject
   `repo:<owner>/<repository>:environment:schemas`, and audience
   `api://AzureADTokenExchange`. Assign it **Storage Blob Data Contributor** on
   the storage account (or scoped to its `$web` container). No secrets are
   stored; the workflow authenticates via OpenID Connect.

#### DNS

- Add a `CNAME schemas.projections.githubnext.com` record pointing to the Front
  Door endpoint host (`<endpoint>-<hash>.z01.azurefd.net`).
- Add the `TXT _dnsauth.schemas.projections.githubnext.com` record that Front
  Door provides to validate domain ownership.

#### GitHub

1. Create an environment named `schemas`, before the federated credential above
   trusts it: GitHub creates an environment a job names that doesn't exist,
   without protection. Give it at least one required reviewer, and restrict its
   deployments to selected tags with the one rule `v*.*.*`, so only releases can
   publish. **Publish schemas** checks both and publishes nothing until they
   hold, as the other publish workflows do.
2. Add the following repository variables under Settings → Secrets and variables
   → Actions → Variables (none of these are secrets):

   | Variable                        | Value                                      |
   | ------------------------------- | ------------------------------------------ |
   | `SCHEMAS_AZURE_CLIENT_ID`       | The publishing identity's client ID        |
   | `SCHEMAS_AZURE_TENANT_ID`       | Its tenant ID                              |
   | `SCHEMAS_AZURE_SUBSCRIPTION_ID` | The storage account's subscription         |
   | `SCHEMAS_STORAGE_ACCOUNT`       | The storage account name                   |
   | `SCHEMAS_STORAGE_CONTAINER`     | Optional: the container, `$web` by default |

### Verify

Once provisioning is done, trigger **Publish schemas** with the latest release
tag, then check the live response headers:

```sh
curl -sI -H 'Origin: https://vscode.dev' https://schemas.projections.githubnext.com/extraction/v0.json
```

You should see status `200`, `content-type: application/schema+json`,
`access-control-allow-origin: *`, and `cache-control: public, max-age=300`.
Checking a versioned snapshot such as `…/extraction/v0/0.2.0.json` should return
`cache-control: public, max-age=31536000, immutable`.

### Moving from GitHub Pages

Provision everything above, then run **Publish schemas** for every release tag,
oldest first, so the storage account holds the same files as the site. Compare a
few files with the live site, then point the `CNAME` record at Front Door and
remove the custom domain from the GitHub Pages settings. Finally, remove
`schemas-pages` from `post-announce-jobs` in `dist-workspace.toml`.
