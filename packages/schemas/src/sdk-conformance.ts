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
  {name: 'pipeline', required: false, description: 'Pipelines of named stages and their composition.'},
  {
    name: 'extension-harness',
    required: false,
    description: "The extension test harness: what an extension preserves of a built-in's items, and the extractions it reads.",
  },
  {name: 'redaction', required: false, description: "#1179's shared Redaction utility."},
  {
    name: 'guarantees',
    required: false,
    description: 'What stages need and give: guarantees, checked when a pipeline is composed and after each stage runs (decision 0231).',
  },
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
    name: 'scope-globs',
    tier: 'core',
    cases: 'sdk/scope-globs.json',
    description:
      "Protocol cases whose request declares its scope with globs: the subject anchors it holds, as the runner's own matcher answers, and those it doesn't. Generated from the runner's matcher.",
  },
  {
    name: 'round-trip',
    tier: 'core',
    cases: 'sdk/round-trip.json',
    description: "A request or an extraction using every property, decoded into the SDK's types and encoded again, unchanged.",
  },
  {
    name: 'failures',
    tier: 'core',
    cases: 'sdk/failures.json',
    description:
      'An extractor that ends with an error, raised as its language raises one; the failure report it writes and its exit status.',
  },
  {
    name: 'result',
    tier: 'core',
    cases: 'sdk/result.json',
    description:
      'An extractor whose request names a result file, printing to stdout around publishing; the document it publishes there, which stdout never carries.',
  },
  {
    name: 'contract',
    tier: 'core',
    description: "A constant of the contract by name, and the value the SDK uses: the contract's, which every SDK echoes.",
  },
  {
    name: 'declared-paths',
    tier: 'paths-and-processes',
    cases: 'sdk/declared-paths.json',
    description:
      'Protocol cases that read paths and check anchors as a definition declares them: resolved lexically, leaving the project but never the repository, never through a link, and with `/` as their only separator; the text or answer each gives, or why it is refused. Its revisions hold contents, links and a folder outside them.',
  },
  {
    name: 'tokens',
    tier: 'tokens',
    cases: 'token-estimates.json',
    description: "Text, an estimator version and a family; the reference estimator's estimate, or its message.",
  },
  {
    name: 'composition',
    tier: 'pipeline',
    cases: 'sdk/composition.json',
    description:
      'Pipelines of stages and operations on them (before, after, in place of, without); the order the stages run in, or the shared message for a stage the pipeline lacks or has twice.',
  },
  {
    name: 'guarantees',
    tier: 'guarantees',
    cases: 'sdk/guarantees.json',
    description:
      "A guarantee's value made from an extractor and a name, or the shared message for one that isn't valid; or a pipeline of stages that need and give guarantees, some checked, and operations on it; the stages' names, or the names of the stages as they run, or the shared message for the first guarantee a stage needs before one gives it, a replacement drops or a check finds broken.",
  },
  {
    name: 'preservation',
    tier: 'extension-harness',
    cases: 'sdk/preservation.json',
    description:
      "A built-in's extraction and an extension's; the items the extension adds, or the shared message for one it lost or changed, another schema or another extraction when run again.",
  },
  {
    name: 'well-formed',
    tier: 'extension-harness',
    cases: 'sdk/well-formed.json',
    description:
      "An extraction the harness reads, checked against the structure every harness promises: closed fields, number and nesting bounds, missingInputs, and the shape of volatile and presentation declarations; that it is well formed, or the shared message for the first problem, as the Engine finds it first. Generated from the Engine's reading.",
  },
]
