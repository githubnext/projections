---
section: renderer-authors
---

- **Say what kind of thing a section or card is with a subject icon, in two places only** (#560). Pass `icon` to `Group` for the subject a section holds (when every card is one kind, that is the only icon it needs), or to `EntityCard` beside its `kind` word. Choose from `subjectIconNames` (`route`, `command`, `package`, `table`, `schema`, `event`, `job`, `host` for a service…) only for kinds your renderer knows, never by guessing from a data field. Don't put subject icons in rows, values, chips, table cells or statuses: the new `subject-icons` check fails them there. `projections init` renderers start with a `kindIcons` map wired to `Group icon`; see [subject icons](docs/guides/renderer-kit-type.md#subject-icons).
