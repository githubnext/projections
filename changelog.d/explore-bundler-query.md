---
section: fixes
---

- **`explore` reads a bundler query as part of the import, not the file** (#PR). An import such as `./embed.css?inline` (Vite's `?inline`, `?raw`, `?url` and `?worker`) of a committed file was reported as code Git doesn't list that needed generating first, with an unrelated script proposed as the prepare step. The query is now ignored when resolving the file, and a script whose output flag (`--output`, `-o`, `--outfile`, `--out-dir`) names another file isn't proposed to generate it.
- **`explore` finds a pattern export's sources in a directory named like a test fixture** (#PR). A pattern export such as `./lib/fixtures/*` to `./src/lib/fixtures/*` was reported as matching no committed source, because explore leaves `fixtures`, `test` and similar directories out of detection. Files a package's pattern exports name are now read even there.
