---
section: fixes
---

- **`check` and `doctor` name the SDK tarball a renderer package should install** (#sdk-hint-names-the-tarball). When a custom renderer's `@githubnext/projections-sdk` isn't this CLI's, or still has its former name, the fix named a development build's SDK only as "the tarball npm pack makes in the checkout this projections was built from". It now names the matching tarball this machine has and says to copy it into the renderer's `vendor/` directory and `npm install` it from there. It takes the tarball from the directory `PROJECTIONS_RENDERER_PACKAGES` names, then from a `packages` directory shipped beside the `projections` executable, then this CLI's release, then a development build's checkout pack.
