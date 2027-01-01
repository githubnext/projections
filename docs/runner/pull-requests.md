# Comparing a pull request

To compare a GitHub pull request on your machine, fetch its head and compare it
from its merge base with the base branch:

```sh
git fetch origin pull/42/head
projections compare main...FETCH_HEAD
```

`main...FETCH_HEAD` compares from the merge base of `main` (the pull request's
base branch) and the fetched head, as the pull request does. Projections runs
the projections' code on both revisions as a test runner runs tests, so compare
pull requests you'd run the tests of.

## `projections pr` (deprecated)

```sh
projections pr 42 -R example/application --id files --output /tmp/new-pr-review.json
projections pr https://github.com/example/application/pull/42
```

`projections pr` is deprecated, and removed in 0.19.0: a pull request is a
forge's, not Projections', whose core knows Git. It prints a warning saying so,
then does what the commands above do: it fetches the pull request's head and
compares it with its merge base as `projections compare` does, running the
projections' code as every command does. Use the two commands above instead.

Pass either a pull request number or a full URL. A URL identifies the host and
repository automatically; for a bare number, specify `-R [HOST/]OWNER/REPO`
(defaulting to `github.com`) or let the CLI fall back to your checkout's
`origin` remote. Repository names may start with `.`, `_`, or `-` (for example
`owner/.github`), while extra path segments and bare `.` or `..` names are
rejected.

The CLI fetches the pull request with bounded `gh api` and Git invocations,
using your existing GitHub authentication only to download the data. The
resulting `projections.pull-request` (version 0) document records the exact base
and head commits along with their computed merge base, then compares merge base
to head, using the merge base's definitions (`"definition": "base"`). Its
`execution` is `trusted`, as every command runs projections' code; a document an
earlier release wrote says `untrusted`.

Only definitions committed at the merge base and head count: `pr` never reads
your checkout's working tree, so a projection you have adopted but not committed
isn't compared. Commit its definition to the base branch to compare pull
requests with it. When neither revision defines any projections, `pr` fails with
a message naming both commits, rather than reporting an empty comparison. A
projection named with `--id` that neither revision defines fails with a message
saying where `pr` looked.

`changedProjections` lists every projection whose definition or component code
the pull request modifies, along with its notices; any projection newly added by
the pull request is shown at the head revision alone (`head-only`).

By default the command prints each comparison as text. Pass `--json` to print
the document, or `--output FILE` to write it to a new file. No Projections
command or host reads the document back: **Projections: Open Artifact…**
(`serve --stdio --document FILE`) opens saved extractions and comparisons, not
it. Note that controlled transport tests do not imply live GitHub authentication
acceptance.

Fetched Git objects go into a fresh, disposable bare cache rather than your
checkout or refs. `--cache` selects only the existing parent directory for that
cache; the cache itself is deleted after success, failure, or cancellation and
never stores credentials. Git hooks, submodules, global Git config, and external
or file protocols are all disabled.

Each acquisition subprocess has a 30-second limit and bounded output, with a
60-second overall deadline. A 100 ms cache monitor and a final verification pass
reject repositories over 256 MiB or 50,000 entries. Because the monitor is not a
filesystem quota, a hostile transfer can briefly exceed the limit before being
terminated. Large repositories fail rather than returning truncated extractions:
the base and head commits come with their history, so a repository whose history
is larger than the cache fails however small the pull request is. The failure
names the bound the fetch passed
(`Stopped fetching pull request #42: its commits and their history take more than the 256 MiB its cache may hold`),
and its hint says how to compare the pull request in a clone of the repository
instead.

Before running any extraction, the CLI verifies that the PR metadata matches the
exact target and immutable commits, that fetched refs point to those commits,
and that a merge base exists. Transport authentication environment variables are
stripped before extraction—even if a projection asks for them in its allowlist.
The trusted operator's `GIT_EXEC_PATH` is kept during acquisition so relocated
Git installations can find their HTTPS helpers, while Git config, redirection,
and loader environment variables remain isolated. The runner passes
`GIT_EXEC_PATH` and `GIT_TEMPLATE_DIR` to every Git it runs, and to a built-in
extractor that reads Git objects, but never to a custom extractor, and never
records them in artifacts.
