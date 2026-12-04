---
section: renderers
---

- **Dependency graphs fold transitive churn into direct dependencies** (#PR). Transitive packages that only come or go with an added or removed direct dependency now fold into that dependency's summary card, which arrives or leaves with it. The owning card presents them so the host still finds them there. A webpack-to-Rspack migration used to draw about 150 transitive packages and push the workspace and its eight direct changes out of the image. It now draws the workspace, those eight changes and their summary cards. Packages that change for any other reason, such as a version bump under an unchanged dependency, still show. The `npm-bundler-migration` and `npm-mass-removal` scenarios show both cases.
