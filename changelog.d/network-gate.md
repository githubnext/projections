---
section: authoring
---

- **The CLI says before it goes online** (#PR). Every network access the CLI starts itself goes through one gate, which prints a line on stderr first: `projections: looking up CI's extraction of 3f2a1c0 in github.com/owner/repo with gh`, `projections: downloading CI run 4242's projections artifact …`, `projections: reading pull request #12 of owner/repo …`, and `projections: fetching 212 files of 3f2a1c0 from origin: this is a partial clone`. Nothing new goes online: the same accesses as before (`--ci`, `projections pr`, the Pull request… choice and a partial clone's fetches), now said ([no surprise network use](docs/design/proposals/network.md)).
