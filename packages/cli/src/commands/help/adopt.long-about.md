Keep projections `projections explore` proposed, or any built-in extractor by ID
(`projections adopt repository-map`). Each is written to
.github/projections/\<id>.json (or .projections/ when the repository uses that),
from the extractor's template, and never over an existing file. The recent
changes each showed the most on are added to .projections-bookmarks.json, so the
team can come back to them. A change too large to read (more than 200 changed
items, or a picture past the renderers' limits) is skipped for the next most
changed, and reported on standard error and in --json's skipped. Preview with
--dry-run. Then add them to CI with your coding agent: projections help agents
ci.
