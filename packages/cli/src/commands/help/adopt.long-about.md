Keep projections `projections explore` proposed, or any built-in extractor by ID
(`projections adopt repository-map`). Each is written to
.github/projections/\<id>.json (or .projections/ when the repository uses that),
from the extractor's template, and never over an existing file. A candidate
explore says can't extract as proposed (a need it marks blocking, such as a
settings module it couldn't find) isn't written: adopt says what it needs. The
recent changes each showed the most on are added to .projections-bookmarks.json,
so the team can come back to them; a change that only moved versions (a
dependency or action bump) isn't one. To find them, adopt reuses the results of
each projection's latest `projections explore --sweep` that finished wherever
its changes, the projection's definition and the CLI version still match, and
sweeps only the rest; a sweep that was stopped is never used. A change too large
to read (more than 200 changed items, or a picture past the renderers' limits)
is skipped for the next most changed, and reported on standard error and in
--json's skipped. Preview with --dry-run. Then add them to CI with your coding
agent: projections help agents ci.
