# Pin the Action

[Add Projections to CI](ci.md) and
[Pull request comments](pull-request-comments.md) reference the Action and the
pull request workflow at `@v0`. `@v0` is a tag. It moves to each new v0 release,
and whatever commit it points to runs in your repository with the permissions of
the job that uses it, such as the pull request workflow's
`pull-requests: write`. Pinning fixes the commit, so a new release runs only
once you accept it in a change you review: pin the steps with a lockfile, and
the pull request workflows by a commit SHA. [Dependabot](#keeping-pins-current)
proposes each new release as a pull request.

`@v0` stays the simplest choice. Each v0 release reaches your workflows without
a change of your own, but it runs without your review.

## The steps: a lockfile

GitHub's
[workflow dependency lockfile](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles),
`.github/workflows/actions.lock`, pins every action your workflows use to a
commit, including the actions those actions use, such as the
`actions/upload-artifact` the project command runs. It also records the numeric
IDs of each action's repository and owner, which GitHub Actions checks when the
workflow runs, so a different repository that later takes the name can't stand
in for it. Generate it with the `gh actions-lock` extension, from the root of
your repository:

```sh
gh extension install github/gh-actions-lock
gh actions-lock
```

It narrows `githubnext/projections@v0` to the release `v0` points to, such as
`githubnext/projections@v0.16.0`, and the project command installs the CLI
release that tag names, so the CLI is pinned with it. Review the diff, and
commit the workflows and the lockfile together. Run `gh actions-lock` again when
you add a workflow or change a `uses:` line:
[Locking action dependencies](https://docs.github.com/en/actions/how-tos/secure-your-work/lock-workflow-dependencies)
has the details.

## Without a lockfile: a commit SHA

Where you can't use a lockfile, pin each step to the release's full commit SHA,
with the release in a comment on the same line, and set `version` to that
release:

```yaml
- uses: githubnext/projections@<commit SHA> # v0.16.0
  with:
    version: v0.16.0
```

The Action can't tell which release a commit is, so without `version` a step
pinned to a commit installs the latest CLI release
([where the CLI comes from](action-cli.md#where-it-comes-from)). Dependabot
updates the SHA and the comment but not `version`, so change `version` in the
same pull request.

## The pull request workflows: a commit SHA

A lockfile doesn't pin a call to a reusable workflow (`jobs.<job_id>.uses`), so
call the [pull request workflow](pull-request-comments.md) by the full commit
SHA of a release, with the release in a comment:

```yaml
jobs:
  pull-request:
    uses: githubnext/projections/.github/workflows/pull-request.yml@<commit SHA> # v0.16.0
```

Its comment job has `pull-requests: write`, and the
[images step](pull-request-comments.md#images-in-the-comment),
`pull-request-images.yml`, has `contents: write`, so call both at the same SHA.
The workflows run each Projections command at their own commit (with `$/`), so
that one SHA pins the commands too. Use the same release as the step.

## Finding a release's commit

This prints the full, 40-character SHA of the commit release v0.16.0 points to:

```sh
gh api repos/githubnext/projections/commits/v0.16.0 --jq .sha
```

The [releases page](https://github.com/githubnext/projections/releases) links
each release's commit as well.

## Keeping pins current

Dependabot's version updates for `github-actions` open a pull request for each
new release. It updates a commit SHA and the release in its comment, reusable
workflow calls included, and in a workflow onboarded to the lockfile it updates
the lockfile's entry in the same pull request:

```yaml
# .github/dependabot.yml
version: 2
updates:
  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: weekly
```

See
[Keeping your actions up to date with Dependabot](https://docs.github.com/en/code-security/how-tos/secure-your-supply-chain/secure-your-dependencies/auto-update-actions).
