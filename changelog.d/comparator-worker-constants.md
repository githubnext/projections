---
section: behaviour-changes
---

- **The comparator runtime's Worker imports one more module, `constants/worker.js`**. Its numbers (the sandbox's default and largest deadlines, memory and byte caps, and the packed result's layout) are now named in `dist/constants/worker.js`, which `worker-entry.js` imports through `execute.js` and `abi.js`. A host that serves the comparator Worker's files from a fixed list adds `constants/worker.js` beside them (the Inspector serves it at `comparator/constants/worker.js`); hosts that bundle `worker-entry.js` need no change. See [the host guide](docs/guides/host.md).
