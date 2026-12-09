---
section: fixes
---

- **A grouped `typescript-public-api` that runs out of memory at a revision reads its packages one at a time** (#PR). `explore` groups a monorepo's small packages into one definition, sized from the working tree, but an older revision can need far more memory for the same packages: on excalidraw, every revision before its move to pnpm, whose tsconfigs' `paths` reach the 540-file app, ran out of Node's heap, so the sweep was `partial`. Such a revision is now read again one package at a time, and the extractions are merged into one with the same IDs, since each declaration's ID carries its package. Revisions where the group fits are still one extraction. A package that runs out of memory on its own fails with an error naming its tsconfig.
