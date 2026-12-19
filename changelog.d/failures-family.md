---
section: authoring
---

- **A TypeScript extractor's unexpected error is a failure report** (#PR), as a Rust extractor's is, so Projections names it rather than a line of stderr. Once a TypeScript extractor has read its request from stdin, it reports an exception it doesn't catch, or a rejected promise. The report's summary is the error's message, then its causes' (`cause`), joined with `: `, or `The extractor failed` when they say nothing; it keeps its first 1,000 characters. The error itself, with its stack and causes, goes to stderr, and the extractor exits with status 1.
