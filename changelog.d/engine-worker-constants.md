---
section: behaviour-changes
---

- **The engine Worker imports one more module, `constants/worker.js`**. Its numbers (the engine's limits, the packed Wasm result's layout) are now named in `dist/constants/worker.js`, which `worker-entry.js` imports through `transport.js`, `wasm-transport.js` and `comparator-transport.js`. A host that serves the engine Worker's files from a fixed list, rather than the package's `dist/` directory as it is, adds `constants/worker.js` beside them (the Inspector serves it at `engine/constants/worker.js`); hosts that bundle `worker-entry.js` need no change. See [the host guide](docs/guides/host.md).
