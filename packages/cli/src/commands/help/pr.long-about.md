Deprecated, and removed in 0.19.0: a pull request is a forge's, not
Projections'. Fetch the pull request's head and compare it instead, which is
what this command does.

```text
git fetch origin pull/42/head
projections compare main...FETCH_HEAD
```

It acquires the pull request's base and head commits with the GitHub CLI (gh) in
a disposable cache and compares the merge base with the head as `compare` does,
running projections' code as every command does. It reads only the definitions
committed at the pull request's merge base and head, never this checkout's
working tree, so commit a projection's definition to the base branch to compare
pull requests with it.
