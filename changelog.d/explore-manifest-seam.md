---
section: fixes
---

- **`explore` reads a package's exports by `typescript-public-api`'s own rules** (#explore-manifest-seam). Explore kept its own copy of how the extractor reads `package.json` (`exports` subpaths and conditions, `typesVersions`, pattern exports), which had drifted from it in two places, now fixed: a `typesVersions` key whose value isn't a list no longer hides the keys after it (the compiler skips it and looks on, so explore missed a source the extractor finds), and an export target named like a dot-file (`./dist/.internal`) counts as code, as Node reads its extension. The rules now live with the extractor (`packages/extractors/typescript-support`), and a shared set of cases that both the extractor's helper and explore run keeps them from drifting again.
