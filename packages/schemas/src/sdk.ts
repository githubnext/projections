// The extractor SDK contract: what every extractor SDK shares besides the published JSON Schemas. Its constants and
// limits, the codes a run's diagnostics carry, the shared protocol messages and the concept table's names per SDK,
// defined once. scripts/generate.mjs writes it as `fixtures/sdk/contract.json`, which a third-party SDK can read too,
// and tools/sdkgen generates each SDK's constants, messages and the concept table in docs/contracts/extractors.md from
// that file (docs/design/proposals/extractor-sdks.md). No TypeBox import, so readers load it without the schema builder.
import {
  sdkDefaultStdout,
  sdkMaxBasisPartBytes,
  sdkMaxBasisParts,
  sdkMaxErrorBytes,
  sdkMaxRequestBytes,
  sdkMaxStderr,
  sdkMaxStdout,
  sdkMaxUpstreamBytes,
  sdkMaxWarnings,
} from './constants.js'

/** A language an SDK of this repository is written in, as `.sdks/` and the emitters name it. */
export type SdkLanguage = 'typescript' | 'python' | 'rust' | 'go'

/** The SDKs, in the concept table's column order, each with the name its column shows. */
export const sdkLanguages: readonly {language: SdkLanguage; title: string}[] = [
  {language: 'typescript', title: 'TypeScript'},
  {language: 'python', title: 'Python'},
  {language: 'rust', title: 'Rust'},
  {language: 'go', title: 'Go'},
]

/** A size in bytes, written as a multiple of its unit in each language so a reader sees `64 * 1024 * 1024`. */
interface Bytes {
  bytes: number
}

/** One shared constant. Its `name` is camelCase; each SDK spells it in its own case (`MAX_WARNINGS`, `MaxWarnings`). */
export interface SdkConstant {
  name: string
  description: string
  /** A string, a whole number, or a size in bytes. */
  value: string | number | Bytes
}

/** A diagnostic code a failed run's diagnostic carries, which a reader of its result may match. */
export interface SdkCode {
  code: string
  description: string
}

/**
 * A shared message: the words every SDK says for the same protocol error. Its `template` holds `{placeholder}`s, each
 * filled by the SDK as `placeholders` describes (a value `quoted` as JSON, `described` as its kind, or `text` as
 * given), so the messages agree without each SDK copying them.
 */
export interface SdkMessage {
  name: string
  /** When an SDK says it: `the request is not JSON`. */
  when: string
  template: string
  placeholders: Readonly<Record<string, string>>
}

/** One SDK's cell of a concept: the names it declares (`Owner.member`, `name()`), or why it has none. */
export type SdkCell = readonly string[] | {gap: string}

/**
 * A shared concept and each SDK's names for it, the concept table in docs/contracts/extractors.md#sdk-consistency.
 * `constants` names shared constants instead of cells: each SDK's cell is their names in its case, unless `gaps` says
 * why an SDK doesn't offer them yet.
 */
export type SdkConcept =
  | {concept: string; cells: Readonly<Record<SdkLanguage, SdkCell>>}
  | {concept: string; constants: readonly string[]; gaps?: Readonly<Partial<Record<SdkLanguage, string>>>}

/** The constants and limits every SDK shares. */
export const sdkConstants: readonly SdkConstant[] = [
  {name: 'protocolVersion', description: "The extractor protocol's version, of requests and extractions.", value: 0},
  {
    name: 'defaultSchema',
    description: 'The domain schema an extraction declares unless it names another: the general one.',
    value: 'graph/v0',
  },
  {name: 'maxWarnings', description: 'The most warnings one extraction reports; the rest are dropped.', value: sdkMaxWarnings},
  {name: 'maxBasisParts', description: "The most named parts one generated value's basis may have.", value: sdkMaxBasisParts},
  {name: 'maxBasisPartBytes', description: 'The longest value of one basis part, in UTF-8 bytes.', value: sdkMaxBasisPartBytes},
  {
    name: 'maxRequestBytes',
    description: 'The largest request an extractor reads, apart from its upstream extractions.',
    value: {bytes: sdkMaxRequestBytes},
  },
  {
    name: 'maxUpstreamBytes',
    description: 'Room for upstream extractions: up to eight, together twice the 128 MiB the largest extractor output may be.',
    value: {bytes: sdkMaxUpstreamBytes},
  },
  {
    name: 'defaultStdout',
    description:
      "What a tool may write to stdout unless the definition's `execution.maxOutputBytes` raises it: what the extractor itself may write.",
    value: {bytes: sdkDefaultStdout},
  },
  {
    name: 'maxStdout',
    description: "The most a tool may write to stdout: the Engine's extraction limit, the most `execution.maxOutputBytes` may allow.",
    value: {bytes: sdkMaxStdout},
  },
  {
    name: 'maxStderr',
    description: "How much of a tool's stderr is kept: its end, as a build's warnings can run far longer.",
    value: {bytes: sdkMaxStderr},
  },
  {
    name: 'maxErrorBytes',
    description: "The most of an extractor's error its entry point writes to stderr, well inside the runner's 64 KiB bound.",
    value: {bytes: sdkMaxErrorBytes},
  },
]

/** The codes a failed run's diagnostic carries (docs/runner/execution.md). */
export const sdkCodes: readonly SdkCode[] = [
  {code: 'TRUST_REQUIRED', description: 'The extractor runs repository code, and the run is not trusted (`--trust`).'},
  {code: 'INVALID_DEFINITION', description: "The projection's definition is not valid."},
  {code: 'BUILD_OUTPUTS_UNAVAILABLE', description: 'Build outputs the definition declares are not there.'},
  {code: 'RUNNER_ERROR', description: 'Any other failure, an extractor that failed among them.'},
]

const value = 'the value, quoted as JSON'
const kind = 'the value described as its kind: null, a boolean, a number, a string, an array or an object'

/** The shared protocol messages (packages/schemas/fixtures/sdk/protocol.json holds the SDKs to them). */
export const sdkMessages: readonly SdkMessage[] = [
  {
    name: 'noRequest',
    when: 'stdin is a terminal, so no runner sent a request',
    template:
      'No extractor request on stdin. Projections sends one when it runs this extractor (projections show -p <id> --trust); to run it by hand, pipe a request in',
    placeholders: {},
  },
  {
    name: 'requestNotJson',
    when: 'the request is not JSON',
    template: 'The extractor request on stdin is not JSON: {error}',
    placeholders: {error: "the parser's own message, as text"},
  },
  {
    name: 'requestNotObject',
    when: 'the request is JSON but not an object',
    template: 'The extractor request on stdin is not a JSON object',
    placeholders: {},
  },
  {
    name: 'requestProtocolVersion',
    when: 'the request speaks another protocol version',
    template:
      'The extractor request has protocolVersion {version}; this module speaks {protocolVersion}. Use the module of the Projections that runs the extractor',
    placeholders: {version: value, protocolVersion: 'the protocol version the SDK speaks'},
  },
  {
    name: 'requestNoProtocolVersion',
    when: 'the request has no protocol version',
    template:
      'The extractor request has no protocolVersion; this module speaks {protocolVersion}. Use the module of the Projections that runs the extractor',
    placeholders: {protocolVersion: 'the protocol version the SDK speaks'},
  },
  {
    name: 'noRoot',
    when: 'the request has no repository root to read files from',
    template: "This request has no repository.root, so the extractor can't read the examined revision",
    placeholders: {},
  },
  {
    name: 'fileListNotPaths',
    when: "the runner's listing of the revision's files is not a JSON array of strings",
    template: "The revision's file list {file} is not an array of paths",
    placeholders: {file: "the listing file's path, as text"},
  },
  {
    name: 'tokensNeedEstimator',
    when: "tokens were estimated with the definition's estimator, and the definition names none",
    template: '{function} needs the definition to name a token estimator: add "tokens": {"estimator": "1"} to it',
    placeholders: {function: "the SDK's name for estimating tokens with the definition's estimator"},
  },
  {
    name: 'itemsNotCollection',
    when: 'entities or relationships are neither a list nor a map keyed by ID',
    template: '{field} must be an array of objects, or an object of them keyed by ID, not {kind}',
    placeholders: {field: '`entities` or `relationships`', kind},
  },
  {
    name: 'itemNotObject',
    when: 'an item is not an object',
    template: '{field}[{key}] is {kind}, not an object',
    placeholders: {field: '`entities` or `relationships`', key: 'its index, or its key quoted as JSON', kind},
  },
  {
    name: 'itemKeyMismatch',
    when: 'an item keyed by ID has another ID of its own',
    template: "{field}[{key}] has the id {id}; give it its key's, or none",
    placeholders: {field: '`entities` or `relationships`', key: 'its key, quoted as JSON', id: value},
  },
  {
    name: 'itemNoId',
    when: 'an item in a list has no ID',
    template: '{field}[{index}] has no id',
    placeholders: {field: '`entities` or `relationships`', index: 'its index'},
  },
  {
    name: 'itemIdNotString',
    when: "an item's ID is not a nonempty string",
    template: "{item}'s id must be a nonempty string, not {id}",
    placeholders: {item: '`An entity` or `A relationship`', id: value},
  },
  {
    name: 'itemNeedsField',
    when: 'an item lacks a field its kind of item needs, or has one that is not a string',
    template: 'The {item} {id} needs {field}, a string',
    placeholders: {item: '`entity` or `relationship`', id: value, field: 'the field: `kind`, `label`, `from` or `to`'},
  },
  {
    name: 'duplicateId',
    when: 'two items share an ID',
    template: 'Two items have the id {id}; entities and relationships share one set of IDs',
    placeholders: {id: value},
  },
  {
    name: 'schemaNotDomain',
    when: 'the extraction names something other than a domain schema',
    template: 'schema must name a domain schema, such as {defaultSchema}, not {schema}',
    placeholders: {defaultSchema: 'the default schema, quoted as JSON', schema: value},
  },
  {
    name: 'extractionUnknownField',
    when: 'the extraction has a field the protocol does not define',
    template: 'An extraction has no field {field}; besides its entities and relationships it may have {fields}',
    placeholders: {field: value, fields: 'its optional fields, comma-separated'},
  },
  {
    name: 'resultWrittenTwice',
    when: 'the extraction was written a second time',
    template: "{function} already wrote this extractor's extraction; call it once, with everything",
    placeholders: {function: "the SDK's name for writing the extraction"},
  },
  {
    name: 'anchorInvalid',
    when: 'a subject anchor is empty or not a path',
    template: 'An anchor of the subject is a nonempty project-relative path or glob, not {anchor}',
    placeholders: {anchor: value},
  },
  {
    name: 'anchorOutsideProject',
    when: 'a subject anchor leaves the project',
    template: "The anchor {anchor} isn't within the project; name it relative to the project",
    placeholders: {anchor: value},
  },
  {
    name: 'anchorOutsideScope',
    when: "a subject anchor is outside the definition's declared scope",
    template: "The anchor {anchor} is outside the declared scope ({scope}); declare it in the definition's scope",
    placeholders: {anchor: 'its repository-relative path, quoted as JSON', scope: 'the scope, comma-separated'},
  },
  {
    name: 'subjectAbsentWithItems',
    when: 'no subject anchor exists, and the extraction has items',
    template:
      "None of the extractor's subject exists at the revision ({missing}), but its extraction has items; return none when its subject is absent",
    placeholders: {missing: 'the missing anchors in byte order, comma-separated'},
  },
  {
    name: 'diagnosticNotObject',
    when: 'a warning or failure detail is neither a message nor an object with one',
    template: '{label} must be a string or an object with a message, not {kind}',
    placeholders: {label: '`A warning`, or the detail being checked', kind},
  },
  {
    name: 'diagnosticNeedsMessage',
    when: "a diagnostic's message is not a nonempty string",
    template: '{label} needs a message, a nonempty string, not {message}',
    placeholders: {label: '`A warning`, or the detail being checked', message: value},
  },
  {
    name: 'diagnosticFieldNotString',
    when: "a diagnostic's path or code is not a string",
    template: "{label}'s {field} must be a string, not {value}",
    placeholders: {label: '`A warning`, or the detail being checked', field: '`path` or `code`', value},
  },
  {
    name: 'diagnosticFieldNotPositive',
    when: "a diagnostic's line or column is not a whole number from 1",
    template: "{label}'s {field} must be a whole number from 1, not {value}",
    placeholders: {label: '`A warning`, or the detail being checked', field: '`line` or `column`', value},
  },
  {
    name: 'failNeedsSummary',
    when: "a failure's summary is not a nonempty string",
    template: '{function} needs a summary, a nonempty string, not {summary}',
    placeholders: {function: "the SDK's name for reporting a failure", summary: value},
  },
  {
    name: 'basisPartCount',
    when: 'a basis has no parts, or too many',
    template: 'A basis has 1 to {maxBasisParts} parts, not {count}',
    placeholders: {maxBasisParts: 'the most parts a basis may have', count: 'how many it has'},
  },
  {
    name: 'basisPartName',
    when: "a basis part's name is not a letter, then up to 63 letters, digits, `_` or `-`",
    template: 'Basis part {name}: a letter, then up to 63 letters, digits, _ or -',
    placeholders: {name: value},
  },
  {
    name: 'basisVerbatimPart',
    when: 'a basis part kept verbatim is not a nonempty string of at most the limit',
    template: 'Basis part {name} is kept verbatim, so it must be a nonempty string of at most {maxBasisPartBytes} bytes',
    placeholders: {name: 'its name, as text', maxBasisPartBytes: 'the longest a basis part may be, in bytes'},
  },
]

/** No generated-value helpers in the Python module yet. */
const notYet = {gap: 'not yet: the module has no generated-value helpers'}
const notYetShort = {gap: 'not yet'}
const scriptEntry = {gap: 'a script reads `request` and calls `result()`'}
const scriptFail = {gap: '`fail()` writes it and exits'}

/** Each shared concept and each SDK's names for it. */
export const sdkConcepts: readonly SdkConcept[] = [
  {
    concept: 'Read the request',
    cells: {typescript: ['readRequest()', 'request'], python: ['read_request()', 'request'], rust: ['Context::read'], go: ['ReadRequest']},
  },
  {
    concept: "The project's directory",
    cells: {typescript: ['Request.root'], python: ['Request.root'], rust: ['Context::root'], go: ['Request.Root']},
  },
  {
    concept: "The repository's root",
    cells: {
      typescript: ['Request.repositoryRoot'],
      python: ['Request.repository_root'],
      rust: ['Context::repository_root'],
      go: ['Request.RepositoryRoot'],
    },
  },
  {
    concept: 'The project',
    cells: {typescript: ['Request.project'], python: ['Request.project'], rust: ['Context::project'], go: ['Request.Project']},
  },
  {
    concept: "The revision's files",
    cells: {typescript: ['Request.files()'], python: ['Request.files()'], rust: ['Context::files'], go: ['Request.Files']},
  },
  {
    concept: 'The definition',
    cells: {typescript: ['Request.definition'], python: ['Request.definition'], rust: ['Context::definition'], go: ['Request.Definition']},
  },
  {
    concept: 'Its inputs',
    cells: {typescript: ['Request.inputs'], python: ['Request.inputs'], rust: ['input'], go: ['Request.Inputs', 'Request.DecodeInputs']},
  },
  {
    concept: 'Installed dependencies',
    cells: {typescript: ['Request.checkout'], python: ['Request.checkout'], rust: ['Context::checkout'], go: ['Request.Checkout']},
  },
  {
    concept: "The extractor's cache",
    cells: {
      typescript: ['Request.cacheDirectory'],
      python: ['Request.cache_directory'],
      rust: ['Context::cache_directory'],
      go: ['Request.CacheDirectory'],
    },
  },
  {
    concept: 'Trust',
    cells: {typescript: ['Request.trusted'], python: ['Request.trusted'], rust: ['Context::trusted'], go: ['Request.Trusted']},
  },
  {
    concept: 'Upstream extractions',
    cells: {typescript: ['Request.upstream'], python: ['Request.upstream'], rust: ['Context::upstream'], go: ['Request.Upstream']},
  },
  {
    concept: 'A subject anchor, a path',
    cells: {
      typescript: ['Request.subjectExists()'],
      python: ['Request.subject_exists()'],
      rust: ['Context::subject_exists'],
      go: ['Request.SubjectExists'],
    },
  },
  {
    concept: 'A subject anchor, a glob',
    cells: {
      typescript: ['Request.subjectMatches()'],
      python: ['Request.subject_matches()'],
      rust: ['Context::subject_matches'],
      go: ['Request.SubjectMatches'],
    },
  },
  {
    concept: "Report the subject's presence",
    cells: {typescript: ['extraction()'], python: ['extraction()'], rust: ['Context::finish'], go: ['Request.Finish']},
  },
  {
    concept: 'The extraction, checked and sorted',
    cells: {
      typescript: ['extraction()'],
      python: ['extraction()'],
      rust: ['extraction', 'normalize_extraction'],
      go: ['Extraction', 'Normalize'],
    },
  },
  {
    concept: 'Write it, once',
    cells: {typescript: ['result()'], python: ['result()'], rust: ['main'], go: ['Result', 'Write']},
  },
  {
    concept: 'Run the extractor process',
    cells: {typescript: scriptEntry, python: scriptEntry, rust: ['main', 'serve'], go: ['Main']},
  },
  {concept: "The protocol's version", constants: ['protocolVersion']},
  {concept: 'The default schema', constants: ['defaultSchema']},
  {
    concept: "A generated value's basis",
    cells: {typescript: ['basis()'], python: notYet, rust: ['Basis'], go: ['NewBasis']},
  },
  {
    concept: 'Its digest',
    cells: {typescript: ['basisDigest()'], python: notYetShort, rust: ['basis_digest'], go: ['BasisDigest']},
  },
  {
    concept: 'The generation store',
    cells: {typescript: ['generations()'], python: notYetShort, rust: ['Context::generations'], go: ['LoadGenerations']},
  },
  {
    concept: 'Reuse or generate a value',
    cells: {typescript: ['Generations.generate'], python: notYetShort, rust: ['Generations::generate'], go: ['Generate']},
  },
  {
    concept: 'Canonical JSON',
    cells: {typescript: ['canonicalJson()'], python: notYetShort, rust: ['stable'], go: ['CanonicalJSON']},
  },
  {concept: 'The basis limits', constants: ['maxBasisParts', 'maxBasisPartBytes'], gaps: {python: 'not yet'}},
  {
    concept: 'Report a warning',
    cells: {typescript: ['warn()'], python: ['warn()'], rust: ['Context::warn'], go: ['Request.Warn']},
  },
  {
    concept: 'A located message',
    cells: {
      typescript: ['Diagnostic'],
      python: {gap: 'a dict with its fields, or a string for a message alone'},
      rust: ['Diagnostic'],
      go: ['Diagnostic'],
    },
  },
  {concept: 'The most warnings kept', constants: ['maxWarnings']},
  {
    concept: 'Report a failure',
    cells: {typescript: ['fail()'], python: ['fail()'], rust: ['fail'], go: ['Fail']},
  },
  {
    concept: 'The failure, as an error',
    cells: {typescript: scriptFail, python: scriptFail, rust: ['Failed'], go: ['Failed']},
  },
  {
    concept: "Estimate tokens, with the definition's estimator",
    cells: {
      typescript: ['Request.estimateTokens()'],
      python: ['Request.estimate_tokens()'],
      rust: ['Context::estimate_tokens'],
      go: ['Request.EstimateTokens'],
    },
  },
  {
    concept: 'Estimate tokens, with a named estimator',
    cells: {typescript: ['estimateTokens()'], python: ['estimate_tokens()'], rust: ['estimate_tokens'], go: ['EstimateTokens']},
  },
  {
    concept: 'The token estimator versions',
    cells: {typescript: ['TOKEN_ESTIMATORS'], python: ['TOKEN_ESTIMATORS'], rust: ['token_estimators'], go: ['TokenEstimators']},
  },
]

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
    name: 'contract',
    tier: 'core',
    description: "A constant of the contract by name, and the value the SDK uses: the contract's, which every SDK echoes.",
  },
  {
    name: 'tokens',
    tier: 'tokens',
    cases: 'token-estimates.json',
    description: "Text, an estimator version and a family; the reference estimator's estimate, or its message.",
  },
]

/** The contract as `fixtures/sdk/contract.json` holds it. */
export const sdkContract = {
  version: 0,
  description:
    "The extractor SDK contract: the constants, codes, shared messages and concept names every extractor SDK shares besides the published JSON Schemas. Generated from packages/schemas/src/sdk.ts; tools/sdkgen generates each SDK's constants and messages from it.",
  languages: sdkLanguages,
  constants: sdkConstants,
  codes: sdkCodes,
  messages: sdkMessages,
  concepts: sdkConcepts,
  tiers: sdkTiers,
  families: sdkFamilies,
}
