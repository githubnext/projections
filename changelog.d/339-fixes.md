---
section: fixes
---

- **TypeScript extraction reports when Node runs out of memory** (#339). Hitting Node's heap limit while checking a program used to fail with `node exited with signal: 6` and a garbage collector trace. The error now says the program ran out of memory and suggests a narrower tsconfig, `inputs.entrypoints`, or `NODE_OPTIONS=--max-old-space-size`.
- **Timeout errors on proposed projections tell you to adopt them first** (#339). When a proposed projection timed out, the error pointed to `execution.timeoutMs` in a definition that doesn't exist yet. It now says to run `projections adopt <id>` first, then raise the timeout in the definition it writes.
