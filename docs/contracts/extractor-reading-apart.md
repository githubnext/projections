# Reading apart

An extractor whose input is too large to read at once can ask to be run again
reading it in parts: it fails with a report whose `first.code` is `retry-apart`.
The runner then runs it once more, with `PROJECTIONS_READ_APART=1` in its
environment and a fresh timeout of the same size (`execution.timeoutMs`), since
the first run spent its time finding it couldn't. Run so, it reads its parts one
at a time and announces each it begins on stderr (`Reading apart: <part>`), so a
run that still runs out of time says which part it was reading. A grouped
`typescript-public-api` whose packages run out of memory read together does
this. The Rust SDK's `apart` module has `retry_apart`, `reading_apart` and
`announce_part`.

How a failure report is written is in
[failures and warnings](extractors.md#failures-and-warnings).
