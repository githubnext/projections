---
section: behaviour-changes
---

- **Words keep the case they are written in** (#1015). The database renderer names a changed `data` field by the words it declares for the built-in database extractors' fields (`On delete changed`), and any other field as written (`retentionDays changed`), where it used to split and recase the field's name. A renderer that names its subject without a `subjectLabel` starts the absent state with the noun as written (`schema removed`); the built-in renderers declare theirs, so they read as before. A VS Code row status nothing words is its tooltip as written.
