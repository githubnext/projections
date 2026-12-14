# CI example

`projections.yml` runs the [Projections GitHub Action](../../docs/setup/ci.md)
on every pull request and every push to `main`. Each run projects the
checked-out commit (the merge commit for a pull request), uploads the
`projections` artifact
([contract](../../docs/contracts/saved-documents.md#ci-artifacts)), and
summarizes the results in the job summary. It needs `contents: read`. To opt
into a pull request comment, set `comment: true` and grant
`pull-requests: write`. Copy it into `.github/workflows/`; pin
`githubnext/projections` to a release commit if your organization requires
pinned actions. It is the standalone fallback: when a job in your CI already
installs and builds what the extractors need, add the step to that job instead
([where it goes](../../docs/setup/ci.md#where-it-goes)).
