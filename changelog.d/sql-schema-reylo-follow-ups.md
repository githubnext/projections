---
section: fixes
---

- **`sql-schema` orders a Reylo Migrate directory by its lock wherever it finds it** (follow-up to #1525). An sqlc configuration that names a Reylo `migrations` directory now replays it in the order the `reylo.lock` beside it lists, rather than by name, which could run a migration before the table it changes exists. A `reylo.lock` inside the migrations directory is no longer read in place of the one beside it, matching Reylo, which reads only that one.
- **`sql-schema`'s problems with a Reylo lock cite its entries by number** (follow-up to #1525). An entry that repeats an earlier one is reported as a repeat, not as a file the directory doesn't have, and the messages no longer quote what the lock holds (its version, or an entry's fields).
