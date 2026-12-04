---
section: authoring
---

- **OpenRewrite tables generated in CI** (#364). [OpenRewrite data tables](docs/builtins/extractors/openrewrite-data-tables.md#produce-the-tables) no longer suggests generating the tables in CI before Projections runs, because a command that examines a commit, the GitHub Action included, reads only committed tables. It now shows how to compare tables that CI generates: save each revision's extraction from its working tree and compare the two files.
