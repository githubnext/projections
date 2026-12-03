---
section: fixes
---

- **A tracked file whose name has `:` or `\` no longer breaks every projection** (#276, reported by @IgnacioN99). On macOS and Linux, such names are valid file names, so Projections now reads and writes them like any other file. Before, one such file made every projection of the revision fail with `Unsafe repository path`, even projections that never read it. On Windows, names the operating system can't create are skipped and listed in provenance `limitations`, with the reason for each. Paths that collide on a case-insensitive file system are handled the same way. A definition that explicitly requires a skipped name fails and names the file. Paths that would leave the revision's directory or reach `.git` are still refused, and every error from these checks now names the path. `projections doctor` warns about tracked paths this platform can't write. See [Execution](docs/runner/execution.md).
