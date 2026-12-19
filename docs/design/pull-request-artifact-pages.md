# Pull request artifact pages

Status: **decided**, 2026-12-18.

A pull request artifact page (`--pr-artifact`, published to a pull request's
Artifacts tab; see [Pull request artifacts](../setup/pull-request-artifacts.md))
presents one comparison: the one the pull request's compare job made. This
record says where that comparison is made, with which comparator, and what the
page says about it.

## Decision

**A pull request artifact page carries the comparison CI made, with the
projection's own comparator. Every other surface compares in the browser where
it can. No surface ever substitutes a comparator for the one the definition
declares.**

- **Why the artifact page is the exception.** Comparing in the browser lets a
  surface compare any two revisions a reader picks while it runs: the Inspector,
  the viewer, the VS Code extension and an `--html` page all do. Given a saved
  comparison, they compare its extractions again with its comparator, except
  where they can't: a custom comparator whose file they weren't given, or
  another version's default comparator. That one they present as saved, checked
  against both extractions, as an artifact page does. A pull request artifact
  always compares the same two extractions, the pull request's base and head, so
  comparing them again in every reader's browser only costs size and time.
  GitHub's preview frame also allows no WebAssembly or Workers, so a comparator
  would run there only as slow JavaScript, and a page that held one would be
  larger, closer to GitHub's 16 MiB limit for an artifact.
- **The projection's own comparator, always.** The compare job runs the
  comparator the definition declares: the default comparator with its options, a
  built-in comparator, or a custom comparator file, which reaches the job in the
  base branch's push run's artifact (see
  [renderers from source](renderers-from-source.md)). The page never runs
  another one, and holds none: neither a comparator nor any comparator's digest.
- **The page checks what it presents.** It loads the comparison as saved
  (`loadArtifact`'s `comparisons: 'saved'`): the engine checks its changes
  against both extractions, so it can't hide or invent a change, and the page
  refuses a comparison that names another comparator than the definition
  declares. The CLI that writes the page checks the same when it reads a saved
  comparison (`show --from`). The one comparator besides the definition's that
  either accepts is a comparator file someone named explicitly in place of a
  definition's default comparator (`compare --comparator FILE`), which the
  comparison records by its file name, with a notice saying so. The compare job
  never does that: it gives `compare` a comparator file only when the definition
  names one, and then only that file, as the base commit has it.
- **The page says so.** About this projection names the comparator the
  comparison records and says the comparison was made when the page was, then
  checked in the page against both extractions. It never says it compared in
  this browser. Other surfaces keep their wording, which names the comparator
  and says it compared in the browser; for the saved comparisons above that they
  can't compare again, that wording is still to be qualified.

## What the page can't check

A comparison records its comparator's ID and digest. The page checks the ID
against the definition, which both extractions carry, and the changes against
both extractions. It can't check a custom comparator's digest, because that
needs the comparator file and the rules interpreter, which the page doesn't
hold; neither does `show --from`, which writes the page from the saved
comparison without the file. The compare job, which ran the file, is where the
digest is checked. A page whose comparison names the right comparator but was
altered by hand still can't show a change the extractions don't have, or hide
one they do.
