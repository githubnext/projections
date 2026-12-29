---
section: behaviour-changes
---

- **`swift-public-api` needs Swift 6.4 or newer on `PATH`, even to import symbol graphs** (#1967). The built-in is now written in Swift, on the Swift extractor SDK, and it builds and runs its program with the machine's `swift`, outside the repository. A revision without the package or the graphs it reads still needs nothing. The first run on a machine, and the first after upgrading Projections or Swift, builds the program, which takes about a minute, into `swift-builds` in the per-user cache; `projections cache prune` removes older versions' builds. Reading saved graphs still needs no `--trust`. Its IDs are unchanged, and so are its extractions, with two exceptions. A parameter default whose string interpolation holds a string literal of its own (`"x \(String("a,b"))"`) is now read whole, where it used to be cut at the inner quote, so the default and the parameters after it are right. And an unparsable graph's first error is worded differently.
