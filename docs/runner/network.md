# Network use

Projections goes online only when you'd expect it to: as the purpose of a
command that is remote by name, or behind a switch you turned on by name. It
says so before each access, and one switch turns every access off
([no surprise network use](../design/proposals/network.md),
[0040](../../.decisions/0040-no-surprise-network-use.md)).

## What goes online, and when

| Access                                                                                          | When                                                                               |
| ----------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| [`projections pr`](pull-requests.md): the pull request's metadata, and a fetch of its commits   | The command                                                                        |
| A host's Pull request… choice: `gh pr list`, and a fetch of the chosen head when it isn't here  | Opening the picker, and choosing one                                               |
| CI's extractions of a commit ([CI artifacts](caches.md#ci-artifacts-as-a-source)), through `gh` | `--remote`                                                                         |
| Verifying an `--artifact DIR`'s attestation                                                     | `--remote` beside `--artifact DIR` (a directory alone is read offline)             |
| A commit's own Node packages, installed for a trusted extraction whose lockfiles differ         | `--trust` and `--remote`                                                           |
| The files a partial clone (`git clone --filter`) lacks, fetched from its remote                 | Reading a revision whose files aren't here: the clone fetches them whatever you do |
| [Prepare steps](environments.md), extractors, renderer builds                                   | `--trust`: they are the repository's own code, and go online if they do            |

Each access the CLI starts prints one line on stderr first:

```text
projections: looking up CI's extraction of 3f2a1c0d9e8b in github.com/owner/repo with gh
projections: downloading CI run 4242's projections artifact from github.com/owner/repo with gh
projections: installing b41c0de2f1a0's Node packages with npm ci --ignore-scripts … (they may download from your registry)
projections: fetching 212 files of 9c1e7a40b2d3 from origin: this is a partial clone
```

The CLI never checks for updates and sends no telemetry.

## `--remote`

`--remote` lets Projections go online for what it can't compute on this machine:
CI's extractions of a commit, and, with `--trust`, a commit's own Node packages
when its lockfiles differ from the working tree's. Without it, such a commit's
extraction borrows the working tree's packages and is labelled `approximate`,
naming `--remote` as the remedy. A workspace that already holds the commit's
install reuses it without going online.

The commands that extract take it, and so do `serve`, `view` and `mcp`, and
`explore --sweep` and `adopt` for their installs. `"remote": true` in your
[user configuration](environments.md) turns it on for every run, or for one
repository's. `--ci`, and the configuration's `"ci"`, are its deprecated names:
they still turn it on, with a warning, for one more minor release.

## `--offline`

`--offline`, `PROJECTIONS_OFFLINE=1` or `"network": "off"` in your user
configuration turns every access in the table's first six rows off. Each one
that would have happened fails instead, saying which switch refused it: "Not
listing this repository's open pull requests with gh: it needs the network,
which --offline turns off". An install doesn't run, so the side borrows the
working tree's packages and is labelled `approximate`. In a partial clone, the
batched fetch is skipped and the runner's Git runs with `GIT_NO_LAZY_FETCH=1`,
so reading a file the clone lacks fails, saying the clone doesn't have it.
