// What `processes/chokepoint` (../check-processes.mjs) doesn't read, each with why. Every other file of a checked
// language in the repository is read, wherever it is added: this list, and each language's tests, are the whole of what
// is left out. What is here doesn't ship, or isn't Projections' own code when it runs.

/**
 * The paths left out (`paths`, said as the check's output and the maintainers' docs say it), what matches them
 * (`matches`, a path relative to the root, '/'-separated) and why (`reason`, one line).
 */
export const exemptions = [
  {
    paths: 'tools/',
    matches: path => path.startsWith('tools/'),
    reason: "The repository's own command line and scripts, built and run only here; no release ships them",
  },
  {
    paths: "build scripts: build.rs, a package's scripts/ (outside its src/), the Java SDK's Build.java and Swift's Package.swift",
    matches: path =>
      /(?:^|\/)build\.rs$/u.test(path) ||
      (/^packages\/(?:[^/]+\/)*scripts\//u.test(path) && !path.includes('/src/')) ||
      path === 'packages/extractors/sdk-java/Build.java' ||
      /(?:^|\/)Package\.swift$/u.test(path),
    reason: 'They run while a package builds, is released or makes its fixtures, not in a run',
  },
  {
    paths: 'test fixtures: fixtures/',
    matches: path => /(?:^|\/)fixtures\//u.test(path),
    reason: 'Test data, and the scripts that make it, which only tests and maintainers run',
  },
  {
    paths: "conformance drivers: conformance/, Conformance/ and the Rust SDK's examples/conformance",
    matches: path => /(?:^|\/)(?:conformance|Conformance)(?:\/|\.rs$)/u.test(path),
    reason: 'The SDK conformance suite, which starts the extractor it tests',
  },
  {
    paths: 'packages/renderers/testing/',
    matches: path => path.startsWith('packages/renderers/testing/'),
    reason: "The renderers' test harness, a private package that only tests run",
  },
  {
    paths: 'packages/cli/node/',
    matches: path => path.startsWith('packages/cli/node/'),
    reason: "The CLI's copy of the TypeScript SDK, generated from packages/sdk/src, which is read",
  },
  {
    paths: 'packages/cli/templates/',
    matches: path => path.startsWith('packages/cli/templates/'),
    reason: "Starter code `projections init` writes into a repository, where it is that repository's code",
  },
  {
    paths: 'vendored code: packages/vendor/ and _vendor/',
    matches: path => path.startsWith('packages/vendor/') || path.includes('/_vendor/'),
    reason: 'Third-party code, kept as it was published',
  },
  {
    paths: 'examples/',
    matches: path => path.startsWith('examples/'),
    reason: "Example extractors, renderers and comparators to copy, which are the copying repository's code",
  },
  {
    paths: '.github/',
    matches: path => path.startsWith('.github/'),
    reason: "This repository's workflows and its own projections, which are its code as a user's projections are theirs",
  },
  {
    paths: "the repository root's own files (eslint.config.js and its kind)",
    matches: path => !path.includes('/'),
    reason: "The repository's configuration, which no release ships",
  },
]

/** Whether `path` is left out by one of the exemptions. */
export function exempt(path) {
  return exemptions.some(exemption => exemption.matches(path))
}
