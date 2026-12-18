// The extractor SDK conformance suite's tiers and families (docs/contracts/extractors.md#conformance), part of the
// SDK contract (sdk.ts), which `fixtures/sdk/contract.json` holds.

/** A tier of the conformance suite: families an SDK passes whole, or declares it doesn't implement yet. */
export interface SdkTier {
  name: string
  description: string
  /** Whether every SDK passes it: core. */
  required: boolean
}

/**
 * A family of the conformance suite: its cases, in `fixtures/` (`sdk/protocol.json`), or derived from the contract
 * (`contract`), and what a driver does with one.
 */
export interface SdkFamily {
  name: string
  tier: string
  description: string
  /** The file of its cases under `packages/schemas/fixtures`; absent when the runner derives them from the contract. */
  cases?: string
}

/** The conformance suite's tiers, in order (docs/contracts/extractors.md#conformance). */
export const sdkTiers: readonly SdkTier[] = [
  {name: 'core', required: true, description: 'The request, the extraction, the contract and failures: what every SDK passes to ship.'},
  {name: 'paths-and-processes', required: false, description: "Repository-contained paths, and tools run in the runner's supervision."},
  {name: 'generated-values', required: false, description: 'Bases, their digests and the generation store.'},
  {name: 'tokens', required: false, description: "The token estimator's ports, against the reference's answers."},
  {name: 'decomposition', required: false, description: 'Passes, their composition and what an extension preserves.'},
  {name: 'redaction', required: false, description: "#1179's shared Redaction utility."},
]

/** The conformance suite's families. */
export const sdkFamilies: readonly SdkFamily[] = [
  {
    name: 'protocol',
    tier: 'core',
    cases: 'sdk/protocol.json',
    description:
      'A request (or text) and a revision; the accessors, subject checks, warnings, failure or extraction it gives, or the shared message it fails with.',
  },
  {
    name: 'round-trip',
    tier: 'core',
    cases: 'sdk/round-trip.json',
    description: "A request or an extraction using every property, decoded into the SDK's types and encoded again, unchanged.",
  },
  {
    name: 'files',
    tier: 'core',
    cases: 'sdk/files.json',
    description: "A revision and how the runner gives it (a listing, a scope, a project, build outputs, Git objects); the project's files.",
  },
  {
    name: 'canonical',
    tier: 'core',
    cases: 'sdk/canonical.json',
    description: 'A JSON value; its RFC 8785 canonical text, or the shared message for a number JSON cannot hold.',
  },
  {
    name: 'contract',
    tier: 'core',
    description: "A constant of the contract by name, and the value the SDK uses: the contract's, which every SDK echoes.",
  },
  {
    name: 'paths',
    tier: 'paths-and-processes',
    cases: 'sdk/paths.json',
    description: "A path of the revision, read or refused with the reason; a project's path; why Windows can't create a file name.",
  },
  {
    name: 'processes',
    tier: 'paths-and-processes',
    cases: 'sdk/processes.json',
    description: "A tool's output and exit; what is kept of its output, what a failed tool said, or why running it failed.",
  },
  {
    name: 'generations',
    tier: 'generated-values',
    cases: 'sdk/generations.json',
    description: "A basis's parts, and a generation store; the basis, its digest and the value stored for it, or the shared message.",
  },
  {
    name: 'tokens',
    tier: 'tokens',
    cases: 'token-estimates.json',
    description: "Text, an estimator version and a family; the reference estimator's estimate, or its message.",
  },
]
