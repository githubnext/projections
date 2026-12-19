// The decomposable built-ins check's names and limits, which the check and its language adapters share.

export const registryFile = '.built-ins'
export const design = 'docs/design/decomposable-built-ins.md'

/** The module path a Go module in `directory` (repository-relative) must have for `go get` to resolve it. */
export const goModulePrefix = 'github.com/githubnext/projections'
/** The public Go SDK module: any of its packages but `internal` and `cmd` ones is public API. */
export const goSdkModule = `${goModulePrefix}/packages/extractors/sdk-go`
/** The public Rust SDK crate, and the npm package that publishes the TypeScript SDKs. */
export const rustSdk = 'packages/extractors/sdk'
export const npmSdk = '@githubnext/projections-sdk'
export const firstPartyScope = '@githubnext/projections-'

/** A built-in's own code stays a composition: at most this many code lines per entry file, tests excluded. */
export const entryLineCeiling = 300

/** The README heading every decomposed built-in documents its extension point under. */
export const extendingHeading = /^##\s+Extending\b/mu

export const languages = {go: '.go', rust: '.rs'}
export const scriptFile = /\.[cm]?[jt]sx?$/u
