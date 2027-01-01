---
section: behaviour-changes
---

- **`drizzle-schema` leaves PostgreSQL's default `public` schema out of `data.namespace`** (#1622) (#1529). It wrote `"namespace": "public"` on tables, views and enums in `public`; it now leaves `namespace` out for them, as `sql-schema` does for the default schema, so the database renderer draws them without a namespace box. IDs and labels are unchanged. Comparing against an extraction saved by an earlier release shows each such item modified once, with no other change. That includes the first pull requests after upgrading: their base extraction was saved by main's CI with the earlier release, so they show drizzle's default-schema items as modified until main has run with this release. Extract both revisions with the same release to compare only what changed.
