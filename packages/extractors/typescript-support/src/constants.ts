/** Where the helper's options (`--only`) start in `process.argv`: after Node.js, the helper, the extractor and the checkout. */
export const HELPER_OPTIONS_START = 4

/** TypeScript's "Cannot find module '{0}' or its corresponding type declarations." */
export const TS_CANNOT_FIND_MODULE = 2307
/** TypeScript's "Cannot find module '{0}'. Did you mean to set the 'moduleResolution' option to 'nodenext'…?" */
export const TS_CANNOT_FIND_MODULE_RESOLUTION = 2792
/** TypeScript's "Could not find a declaration file for module '{0}'." */
export const TS_NO_DECLARATION_FILE = 7016
/** TypeScript's "Module '{0}' has no exported member '{1}'." */
export const TS_NO_EXPORTED_MEMBER = 2305
/** TypeScript's "Module '{0}' has no exported member '{1}'. Did you mean to use 'import {1} from {0}' instead?" */
export const TS_NO_EXPORTED_MEMBER_DEFAULT = 2614
/** TypeScript's "Module '{0}' has no exported member named '{1}'. Did you mean '{2}'?" */
export const TS_NO_EXPORTED_MEMBER_NAMED = 2724

/** The most warnings a helper reports beside an extraction, as the extractor protocol keeps (docs/contracts/extractors.md). */
export const MAX_WARNINGS = 20

/** Decimal, as versions and counts are written. */
export const DECIMAL = 10
/** Bytes in a mebibyte. */
const MIB = 1024 * 1024

/** The largest input file the helper reads, and the largest request it accepts. */
export const MAX_INPUT_BYTES = 32 * MIB
export const MAX_REQUEST_BYTES = 2 * MIB
/** The most files the helper examines, and the buffer `git ls-files` lists them into. */
export const MAX_INPUT_FILES = 50_000
export const FILE_LIST_BUFFER = 64 * MIB
/** The deepest JSON nesting the helper parses. */
export const MAX_JSON_DEPTH = 64
/** The oldest Node.js release the helper supports: the oldest Node.js release still maintained upstream. */
export const MINIMUM_NODE = 20

/** The oldest `@nestjs/core` with preview mode and the serialized graph. */
export const MINIMUM_NEST: [number, number] = [9, 3]
/** The most bootstrap files a failure names when several call NestFactory. */
export const LISTED_BOOTSTRAPS = 5

/** The TypeScript majors whose compiler API the helper reads, and the first native compiler (which ships the 6 API beside it). */
export const TYPESCRIPT_API_MAJORS = {least: 5, most: 6}
export const TYPESCRIPT_NATIVE_MAJOR = 7
/** TypeScript's "No inputs were found in config file." */
export const TS_NO_INPUTS = 18003
/** The most diagnostics or unresolved types a failure lists, and the errors outside the API's declarations it quotes. */
export const LISTED_DIAGNOSTICS = 20
export const QUOTED_ERRORS = 5
/** The most times programs are rebuilt while resolving files settles them. */
export const MAX_PROGRAM_PASSES = 64
/** Nested types rendered at most: deeper than this a type is spelled by name, or the checker's own text. */
export const MAX_DEPTH = 24
/** Characters a declared type that has no public name may expand to; a longer one is spelled by name. */
export const EXPANSION_BUDGET = 320
/** The largest code point in the Basic Multilingual Plane: one past it takes two UTF-16 code units. */
export const BMP_MAX = 0xffff
/** A version's parts: major, minor and patch. */
export const VERSION_PARTS = 3
