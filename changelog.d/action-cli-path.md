---
section: highlights
---

- **The Action names the CLI it installed as its `cli-path` output** (#PR). `githubnext/projections@v0` now has a `cli-path` output, as the compare command does, so a later step of the job can run the same CLI, as [The step](docs/setup/ci.md#the-step) shows. Use it in place of the undocumented `$RUNNER_TEMP/projections-cli/bin/projections` path.
