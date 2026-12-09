---
section: authoring
---

- **A sweep doesn't extract a candidate explore already knows can't run** (#PR). A candidate whose `needs` explore reports as unmet (an install, such as the repository's own TypeScript that `yarn install` would add, or a need it marks `blocking`) used to be swept on every sampled change, failing each time and taking minutes a change in a large repository. `projections explore --sweep` (and the service's sweep) now leaves it out: its row is `blocked`, with those `needs` and an `error` naming the command that meets them, and it doesn't take one of an extractor's 5 capped places. Naming it with `-p` sweeps it anyway; a candidate already adopted is swept as its definition says.
