---
section: behaviour-changes
---

- **Breaking change for pinned readers: upgrade `compare` and local CLIs before the root Action.** The Action now writes [v2 artifacts](docs/contracts/saved-documents.md#ci-artifacts) with custom comparator files. An older pinned `compare` cannot read artifacts from a floating `githubnext/projections@v0`; move both Actions to `@v0` together or upgrade the reader first. New readers still accept v0 and v1. The base push run supplies the rules that judge a pull request, not the pull request's own copy.
