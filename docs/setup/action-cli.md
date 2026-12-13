# Where the Action's CLI comes from

The [Projections Action](ci.md) runs the Projections CLI, which it installs
before anything else, unless the workflow builds it from source
(`build-from-source: true`) or passes one with `cli-path`.

The release is public on github.com, so installing the CLI takes no token on any
host, `*.ghe.com` and GitHub Enterprise Server included, and asks no GitHub API.
The Action downloads the binary, its `.sha256` and its attestation bundle
(`<asset>.sigstore.json`) from the release and verifies the bundle locally with
`gh attestation verify --bundle`: every certificate must name exactly the
release's approval workflow at its tag, and githubnext/projections's repository
ID. So an older release, another workflow, a renamed repository or one that took
the name can't pass.

The release is the one `version` names, else the Action's own: `@v0.7.0`
installs v0.7.0, and `@v0` the release `v0` points to, read from the Action's
checkout. `latest`, and an Action pinned to a commit or branch, install the
latest release, resolved once from where
`github.com/<repository>/releases/latest` redirects, so the downloads and the
verification name that one release. The install reaches only `github.com`, the
release-asset storage its downloads redirect to
(`release-assets.githubusercontent.com`), and Sigstore's trust roots
(`tuf-repo-cdn.sigstore.dev` and `tuf-repo.github.com`). Another
`cli-repository` is verified against its own name, approval workflow and tag;
its repository ID can't be known without the API.

An explicit `version: v0` on an Action pinned to a branch or commit, or `@v0`
with another `cli-repository`, can't be resolved that way: set a release tag or
`latest`. Releases up to v0.6.0 have no bundle, so the Action can't install
them. Verification is never skipped: if it can't be done (for example, because
the job can't reach those hosts), the step fails. Then set
`build-from-source: true`, or verify the CLI in an earlier step, for example
from your organization's mirror of the release, and pass it as `cli-path`, which
the Action neither downloads nor verifies:

```yaml
- run: |
    cd "$RUNNER_TEMP" && sha256sum --check gh-projections-linux-amd64.sha256
    # gh's own configuration, for github.com, whatever host the runner names.
    GH_CONFIG_DIR="$(mktemp -d)" GH_HOST=github.com gh attestation verify gh-projections-linux-amd64 \
      --bundle gh-projections-linux-amd64.sigstore.json --repo githubnext/projections \
      --cert-identity https://github.com/githubnext/projections/.github/workflows/release-approval.yml@refs/tags/v0.7.0 \
      --source-ref refs/tags/v0.7.0 --format json > verified.json
    jq -e 'length > 0 and all(.[]; .verificationResult.signature.certificate.sourceRepositoryIdentifier == "1457238537")' verified.json
    chmod +x gh-projections-linux-amd64
- uses: githubnext/projections@v0
  with:
    cli-path: ${{ runner.temp }}/gh-projections-linux-amd64
```

## What the install runs

The Action runs the `gh` and `curl` it finds on `PATH`, never ones in the
checkout (on Windows, a bare `gh` would run a `gh.exe` from the current
directory first), from the runner's temporary directory. It removes `GH_TOKEN`,
`GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN` and `GITHUB_ENTERPRISE_TOKEN` from
everything it runs, and gives `gh` an empty configuration directory of its own
and only the environment it needs, so no `gh` configuration on the runner can
add a credential or redirect its requests. `curl` reads no `.curlrc`, and
honours the runner's `HTTPS_PROXY` and `NO_PROXY`.
