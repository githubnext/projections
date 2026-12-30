---
section: fixes
---

- **The TypeScript Drizzle extractor reads files through the SDK and names PostgreSQL foreign keys as PostgreSQL does** (#1842). It reads configs and snapshots with `request.readText()`, which reads only the revision's own files and never follows a link. In PostgreSQL checks and partial indexes, a backslash in a plain `'...'` string is ordinary text, as it is with `standard_conforming_strings`; only `E'...'` strings escape with it. A foreign key name longer than 63 bytes shows as PostgreSQL stores it, one drizzle-kit made (whole, cut or hashed to fit) isn't shown, and two keys whose names share their first 63 characters no longer collapse into one.
