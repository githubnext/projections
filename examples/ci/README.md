# CI example

`projections.yml` runs the [Projections GitHub Action](../../docs/setup/ci.md)
on every pull request and every push to `main`. It compares each pull request
from its merge base to its head with the base's definitions, shows each pushed
commit, uploads the `projections` artifact
([contract](../../docs/contracts/saved-documents.md#ci-artifacts)) and
summarizes each run in its job summary and in one pull request comment. It needs
`contents: read`, plus `pull-requests: write` for the comment. Copy it into
`.github/workflows/`; pin `githubnext/projections` to a release commit if your
organization requires pinned actions. It is the standalone fallback: when a job
in your CI already installs and builds what the extractors need, add the step to
that job instead ([where it goes](../../docs/setup/ci.md#where-it-goes)).

## Animate a CI workflow change

Use a separate manual workflow when a reviewer wants to see how jobs and their
dependencies changed between two commits. Keep using
[snapshots](../../docs/setup/ci.md#snapshots) for a README image of the current
pipeline.

This example compares `.github/workflows/ci.yml` with the built-in
`github-actions-jobs` extractor. For the pinned CLI version below, save this
definition as `.github/projections/ci-jobs.json` on the branch that runs the
workflow. Change `workflowPath` if your workflow has a different name.

```json
{
  "id": "ci-jobs",
  "title": "CI jobs",
  "extractor": "github-actions-jobs",
  "renderer": "dag",
  "inputs": { "workflowPath": ".github/workflows/ci.yml" }
}
```

Save this as `.github/workflows/animate-ci.yml` on the default branch. Run it
from the Actions tab with two commit SHAs, or pass them with
`gh workflow run animate-ci.yml -f before=BASE_SHA -f after=HEAD_SHA`.

```yaml
name: Animate CI changes
on:
  workflow_dispatch:
    inputs:
      before:
        description: Before commit SHA
        required: true
        type: string
      after:
        description: After commit SHA
        required: true
        type: string

permissions:
  contents: read

concurrency:
  group: animate-ci-${{ github.ref }}
  cancel-in-progress: true

jobs:
  animate:
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@v6.1.0
        with:
          fetch-depth: 0
          persist-credentials: false
      - name: Install Projections
        shell: bash
        env:
          GH_TOKEN: ${{ github.token }}
        run: |
          release=v0.4.0
          asset=gh-projections-linux-amd64
          mkdir -p "$RUNNER_TEMP/projections-bin"
          cd "$RUNNER_TEMP/projections-bin"
          gh release download "$release" --repo githubnext/projections --pattern "$asset"
          gh attestation verify "$asset" --repo githubnext/projections --source-ref "refs/tags/$release"
          install -m 0755 "$asset" projections
          printf '%s\n' "$PWD" >> "$GITHUB_PATH"

      - name: Compare and render
        shell: bash
        env:
          BEFORE: ${{ inputs.before }}
          AFTER: ${{ inputs.after }}
        run: |
          before="$(git rev-parse --verify --end-of-options "$BEFORE^{commit}")"
          after="$(git rev-parse --verify --end-of-options "$AFTER^{commit}")"
          output="$RUNNER_TEMP/ci-comparison"
          mkdir -p "$output"
          projections compare "$before..$after" -p ci-jobs \
            --definition-revision working-tree --output "$output/comparison.json"

          printf '### CI jobs\n\nBefore: `%s`\n\nAfter: `%s`\n\n' "$before" "$after" >> "$GITHUB_STEP_SUMMARY"
          changes="$(jq '.comparison.changes | length' "$output/comparison.json")"
          if [ "$changes" -eq 0 ]; then
            printf 'No changes tracked by CI jobs.\n' >> "$GITHUB_STEP_SUMMARY"
            exit 0
          fi
          printf '%s tracked changes.\n' "$changes" >> "$GITHUB_STEP_SUMMARY"

          if ! command -v ffmpeg >/dev/null; then
            sudo apt-get update
            sudo apt-get install -y --no-install-recommends ffmpeg
          fi
          frames="$RUNNER_TEMP/ci-frames"
          projections show --from "$output/comparison.json" --frames "$frames" --theme dark --fps 12.5
          cd "$frames"
          jq -r '.frames | (.[] | "file \(.file)\nduration \(.durationMs / 1000)"), ("file \(.[-1].file)")' \
            frames.json > frames.txt
          ffmpeg -loglevel error -f concat -i frames.txt -vf format=rgba \
            -fps_mode vfr -plays 0 -f apng "$output/ci-jobs.png"

      - uses: actions/upload-artifact@v7.0.2
        id: upload
        with:
          name: ci-comparison
          path: ${{ runner.temp }}/ci-comparison
          if-no-files-found: error
      - name: Link the comparison
        shell: bash
        env:
          ARTIFACT_URL: ${{ steps.upload.outputs.artifact-url }}
        run: printf '\n[Download the comparison](%s)\n' "$ARTIFACT_URL" >> "$GITHUB_STEP_SUMMARY"
```

Both commits are extracted with the definition from the checked-out branch. The
artifact contains the comparison JSON and, if there are tracked changes, a
looping animated PNG. Share the run from a PR or download the image to attach it
to the discussion. The workflow uses the runner's Chrome and installs FFmpeg if
needed. See [animation options](../../docs/runner/commands.md#images) for more
ways to render the comparison.
