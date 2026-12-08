---
section: fixes
---

- **Build outputs written before the checkout moved to another commit are no longer read as its own** (#PR). Git leaves ignored files alone on checkout, so extracting a pull request's base in place after building its head read the head's build output (OpenRewrite data tables, say) and reported no changes. When the newest build output was written before `HEAD` last moved to other files, as its reflog records, the extraction now fails, naming the file and the move and saying to run the step that produces them again. Commits, which record the working tree, don't count as moves. Reported in [Discussion #588](https://github.com/githubnext/projections/discussions/588).
- **The Action annotates a rule violation on the code its evidence cites** (#PR). Every violation was annotated on the rules file, so it didn't appear in the pull request's diff. A violation is now annotated on the first file the items it names cite in the extraction's evidence, at the line when the evidence records one, and stays on the rules file when they cite none.
