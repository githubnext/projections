Keep projections `projections explore` proposed, or any built-in extractor by ID
(`projections adopt repository-map`). Each is written to
.github/projections/\<id>.json (or .projections/ when the repository uses that),
from the extractor's template, and never over an existing file. The recent
changes each showed the most on are added to .projections-bookmarks.json, so the
team can come back to them. To find them, adopt reuses the latest
`projections explore --sweep` results wherever its changes, the projections'
definitions and the CLI version still match, and sweeps only the rest. Preview
with --dry-run. Then add them to CI with your coding agent: projections help
agents ci.
