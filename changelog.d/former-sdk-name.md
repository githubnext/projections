---
section: fixes
---

- **A renderer still on the SDK's former name is told the rename and its fix** (#PR). A renderer package whose `package.json` still depended on `@githubnext/projections`, the SDK's name before it became `@githubnext/projections-sdk`, made `npm run tools -- install --only npm --project` fail with npm's `ENOENT`, and `projections doctor` and `check` said nothing. `tools install` now stops before changing anything and gives the one-line fix, `npm pkg delete "dependencies.@githubnext/projections"`, after which it adds `@githubnext/projections-sdk`. `doctor` and `check` warn with the same fix and the release tarball to install. The renderer's imports need `@githubnext/projections/` replaced with `@githubnext/projections-sdk/` too.
