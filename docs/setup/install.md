# Install the CLI

Projections ships as a single self-contained executable per platform. All it
requires is Git plus whatever toolchains your own projections invoke—it never
needs Node.js unless your project already uses it.

You can hand this prompt to your coding agent to install it for you, or follow
the steps below yourself:

```prompt Copy install prompt
Install the Projections CLI by following https://github.com/githubnext/projections/blob/main/docs/agents/install.md
```

## Download and verify

Each release has the executable for each platform, its `.sha256` file and its
attestation bundle, `<asset>.sigstore.json`, on
[GitHub releases](https://github.com/githubnext/projections/releases):

| Platform                               | Asset                              |
| -------------------------------------- | ---------------------------------- |
| macOS, Apple silicon                   | `gh-projections-darwin-arm64`      |
| macOS, Intel                           | `gh-projections-darwin-amd64`      |
| Linux x64 (static, any distribution)   | `gh-projections-linux-amd64`       |
| Linux arm64 (static, any distribution) | `gh-projections-linux-arm64`       |
| Windows x64                            | `gh-projections-windows-amd64.exe` |
| Windows arm64                          | `gh-projections-windows-arm64.exe` |

Download all three from the release with `curl`, without a token, and verify the
executable before running it. Never skip the verification. The bundle is the
release's GitHub artifact attestation, which ties every asset to the approved
release job that built it; the `.sha256` file comes from the same release, so on
its own it only catches a corrupted download. Pick a release tag, or resolve the
latest release from where its page redirects:

```sh
asset=gh-projections-darwin-arm64   # your platform's asset, from the table above
repo=https://github.com/githubnext/projections
tag=$(curl -fsS -o /dev/null -w '%{redirect_url}' "$repo/releases/latest")
tag=${tag##*/}                      # or an exact release tag, such as v0.6.1
for file in "$asset" "$asset.sha256" "$asset.sigstore.json"; do
  curl -fsSL -o "$file" "$repo/releases/download/$tag/$file"
done
shasum -a 256 --check "$asset.sha256" &&   # Linux: sha256sum --check
  gh attestation verify "$asset" --hostname github.com --repo githubnext/projections \
    --bundle "$asset.sigstore.json" --source-ref "refs/tags/$tag" \
    --cert-identity "$repo/.github/workflows/release-approval.yml@refs/tags/$tag" \
    --format json > verified.json &&
  jq -e 'length > 0 and all(.[]; .verificationResult.signature.certificate.sourceRepositoryIdentifier == "1457238537")' verified.json &&
  echo "$asset is verified"
```

Stop unless it prints that the asset is verified. `gh attestation verify`
accepts only an attestation by the approved release job (`release-approval.yml`)
at that tag, and `jq` checks that it was made in githubnext/projections's
repository, ID 1457238537, which no renamed repository or one that took its name
has. With `--bundle`, `gh` calls no GitHub API and needs no sign-in: it only
fetches Sigstore's trust roots. The `latest` redirect picks the version, so name
an exact tag where it matters which release you get.

On Windows (PowerShell), the same steps:

```powershell
$asset = 'gh-projections-windows-amd64.exe'
$repo = 'https://github.com/githubnext/projections'
$tag = (curl.exe -fsS -o NUL -w '%{redirect_url}' "$repo/releases/latest").Split('/')[-1]
foreach ($file in $asset, "$asset.sha256", "$asset.sigstore.json") {
  curl.exe -fsSL -o $file "$repo/releases/download/$tag/$file"
}
(Get-FileHash $asset).Hash.ToLower()   # must match the digest in the .sha256 file
Get-Content "$asset.sha256"
$verified = gh attestation verify $asset --hostname github.com --repo githubnext/projections `
  --bundle "$asset.sigstore.json" --source-ref "refs/tags/$tag" `
  --cert-identity "$repo/.github/workflows/release-approval.yml@refs/tags/$tag" `
  --format json | ConvertFrom-Json
if (-not $verified -or ($verified.verificationResult.signature.certificate.sourceRepositoryIdentifier -ne '1457238537')) {
  throw "$asset isn't verified"
}
```

These steps apply from v0.6.1, the first release with attestation bundles.

Next, install the binary on your PATH as `projections`:

```sh
install -m 755 gh-projections-darwin-arm64 ~/.local/bin/projections
projections --version
```

On Windows, rename the executable to `projections.exe` and place it in a folder
on your `Path`. Downloading with `curl` also avoids the quarantine (macOS) and
internet-origin (Windows) flags that browsers attach to downloaded binaries.

Each release also includes installer scripts (`projections-cli-installer.sh` and
`projections-cli-installer.ps1`) that fetch the platform archive
(`projections-cli-<target>.tar.xz` or `.zip`, each paired with its own
`.sha256`), verify the archive against the digest embedded in the script, and
install `projections` into `$PROJECTIONS_INSTALL_DIR` (defaulting to
`~/.projections/bin`) while adding it to PATH. They don't install an updater.
While the scripts themselves don't have `.sha256` files, they are attested like
every other asset: every `<asset>.sigstore.json` is the same bundle, covering
the whole release, so verify a script with `gh attestation verify` against the
executable's bundle, as above, and read it before running. The gh-named
executables listed above are identical to the ones inside the archives.

## The VS Code extension

If you'd like an alternate, closer-to-the-code workflow inside VS Code instead
of—or alongside—the agent-driven Projections viewer, each release attaches a
per-platform `.vsix`. Each package bundles that platform's `projections` binary,
so you don't need the CLI on your `PATH`. The extension isn't on the Visual
Studio Marketplace yet.

| Platform             | Asset                                            |
| -------------------- | ------------------------------------------------ |
| macOS, Apple silicon | `projections-vscode-<version>-darwin-arm64.vsix` |
| macOS, Intel         | `projections-vscode-<version>-darwin-x64.vsix`   |
| Linux x64            | `projections-vscode-<version>-linux-x64.vsix`    |
| Linux arm64          | `projections-vscode-<version>-linux-arm64.vsix`  |
| Windows x64          | `projections-vscode-<version>-win32-x64.vsix`    |
| Windows arm64        | `projections-vscode-<version>-win32-arm64.vsix`  |

Download, verify, and install it the same way as the CLI. A `.vsix` has no
bundle of its own: every `<asset>.sigstore.json` is the same bundle, covering
the whole release, so verify it against the executable's:

```sh
vsix=projections-vscode-${tag#v}-darwin-arm64.vsix   # $repo and $tag as above
for file in "$vsix" "$vsix.sha256" gh-projections-darwin-arm64.sigstore.json; do
  curl -fsSL -o "$file" "$repo/releases/download/$tag/$file"
done
shasum -a 256 --check "$vsix.sha256" &&
  gh attestation verify "$vsix" --hostname github.com --repo githubnext/projections \
    --bundle gh-projections-darwin-arm64.sigstore.json --source-ref "refs/tags/$tag" \
    --cert-identity "$repo/.github/workflows/release-approval.yml@refs/tags/$tag" \
    --format json > verified.json &&
  jq -e 'length > 0 and all(.[]; .verificationResult.signature.certificate.sourceRepositoryIdentifier == "1457238537")' verified.json &&
  code --install-extension "$vsix"   # or code-insiders
```

You can also install the `.vsix` via **Extensions: Install from VSIX…** in the
Command Palette. Because a `.vsix` doesn't self-update, repeat these steps when
upgrading to a newer release.

## As a GitHub CLI extension

If you want to invoke the CLI as `gh projections`, install the downloaded binary
as a local GitHub CLI extension from a directory named `gh-projections`
containing an executable with the same name:

```sh
mkdir -p ~/gh-projections
install -m 755 gh-projections-darwin-arm64 ~/gh-projections/gh-projections
cd ~/gh-projections && gh extension install .
gh projections --version
```

On Windows, GitHub CLI runs local extensions through Git for Windows' `sh` and
looks for a file named `gh-projections` without an extension, so place the
binary in the directory under both names:

```powershell
New-Item -ItemType Directory $HOME\gh-projections
Copy-Item gh-projections-windows-amd64.exe $HOME\gh-projections\gh-projections.exe
Copy-Item gh-projections-windows-amd64.exe $HOME\gh-projections\gh-projections
cd $HOME\gh-projections; gh extension install .
```

To upgrade a local extension, replace the binary in that directory. A
release-only companion repository, `githubnext/gh-projections`, will later
mirror these assets so `gh extension install githubnext/gh-projections` and
`gh extension upgrade projections` work directly; until then, download from the
releases page above. There is no built-in self-update command—just download a
newer release when you want to upgrade.

Run `projections licenses` at any time to print the MIT license and third-party
notices bundled in the executable.
