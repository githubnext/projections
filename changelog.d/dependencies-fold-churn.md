---
section: renderers
---

- **A dependency graph leads with the direct dependencies a change adds or removes** (#PR). The packages that arrive or leave only with a direct dependency that arrives or leaves now fold into that dependency's summary card, which arrives or leaves with it, and the card presents them so the host still finds them there. A bundler migration from webpack to Rspack used to draw about 150 transitive packages and push the workspace and its eight direct changes out of the image. It now draws the workspace, those eight changes and their summary cards. A package that changes for any other reason, such as a version bump under an unchanged dependency, still shows. The `npm-bundler-migration` and `npm-mass-removal` scenarios show both cases.
