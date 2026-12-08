---
section: fixes
---

- **The OpenRewrite data tables extractor fails when sibling runs each cover different build modules** (#PR). With rewrite-maven-plugin's `runPerSubmodule`, each module's run writes its own timestamped directory under the directory Maven started in, and the extractor read only the newest, so it silently showed the last module alone. It now fails, naming the modules the newest run lacks and saying to run the recipe once for the whole build. Reported in [Discussion #588](https://github.com/githubnext/projections/discussions/588).
- **The OpenRewrite data tables page describes how several tables directories are read** (#PR). It said the extractor fails when more than one directory matches, while timestamped runs in one directory read the newest. It now describes both cases, and a new [Multi-module builds](docs/builtins/extractors/openrewrite-data-tables.md#multi-module-builds) section says how to produce one run for every module.
