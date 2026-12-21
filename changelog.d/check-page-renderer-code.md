---
section: fixes
---

- **Checking several large graphs in one page no longer crashes it** (#PR). Each renderer frame a check run loaded had an address of its own (a fresh channel nonce in its fragment), so Chromium kept a compiled copy of the renderer for each of the run's hundreds of frames until it next reduced memory: a page checking several large graphs held hundreds of megabytes of code, and a worker started then, such as a fresh graph layout's, ran out of memory and crashed the page (`Target crashed`). The Inspector's check stage, which `projections check`, the fixtures workbench and the testing package's `checkScenario` run, now gives its frames one channel, so the renderer is compiled once and the page keeps about 25 MB between documents.
