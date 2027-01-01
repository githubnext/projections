# The programs an extractor started

The Rust SDK and the Rust built-ins start programs through one recorded place,
so a run lists what that code started. An extractor written with the Rust SDK
reports the programs it started beside its extraction or failure report, as
`started`, when the runner sets `PROJECTIONS_REPORT_STARTED=1` in its
environment (a runner that doesn't read it never sets it, so the extractor adds
nothing it would reject):

```json
"started": [{"program": "/usr/bin/git", "purpose": "Reading the revision with Git",
             "directory": "/work/repo", "outcome": "exited", "exitCode": 0}]
```

Each is the program as started, the `purpose` its code gave (absent when it gave
none), the `directory` it ran in and its `outcome`: `running` (not seen to end),
`exited` with its `exitCode`, `ended` without one (a signal) or `not-started`,
each with a `reason`, or `stopped` by the code that started it. At most 100 are
reported, the latest. The runner adds them to its record of the run's starts as
the extractor's: `--verbose` says each, and a failed extraction's log lists
them. The list is an audit trail of that code, not a guarantee: what those
programs start in turn, and what third-party libraries start internally, is
invisible to it. The Rust SDK starts every program through `launch`, which
`Context::tool` runs its tools with, and reports them
([`launch`](../reference/extractor-sdk.md)). The failure report they travel
beside is in [failures and warnings](extractors.md#failures-and-warnings).
