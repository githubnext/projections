---
section: fixes
---

- **A clean `HEAD` is prepared like every other commit** (#000). A trusted run read a commit that is the checkout's clean `HEAD` in place, where prepare steps never run, so a toolchain extractor that needs a build (a TypeScript library's public API, say) failed on `HEAD` alone and a sweep's signal came out partial, until adopting a proposal left the checkout dirty. Now such a `HEAD` is extracted in a prepared workspace unless the environment's prepare steps are current in the working tree (`projections prepare --trust`); `--in-place` still reads the checkout as it is.
