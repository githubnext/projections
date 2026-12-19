// The extractor helpers' numbers, each named once.

export {MAX_WARNINGS} from './constants/contract.generated.ts'
/** Token estimates' costs are thousandths of a token, and their ranges per mille of the estimate. */
export const MILLI_PER_TOKEN = 1000
/** The radix of the code points in a token weight table's `classes` ranges. */
export const HEX_RADIX = 16
/** The first code point past ASCII. */
export const FIRST_NON_ASCII = 0x80
/** How many errors deep a failure's summary follows an error's `cause`: a cycle ends there. */
export const MAX_FAILURE_CAUSES = 16
/**
 * How many errors, through causes and an `AggregateError`'s, a failure's summary searches for failed child processes
 * whose text it must not repeat.
 */
export const MAX_FAILURE_ERRORS = 256
/** How long a write to a full pipe first waits before it tries again, in milliseconds; it doubles each time. */
export const FULL_PIPE_FIRST_WAIT_MS = 1
/** The longest a write to a full pipe waits before it tries again, in milliseconds. */
export const FULL_PIPE_LONGEST_WAIT_MS = 64
/**
 * A UTF-16 surrogate that isn't half of a pair: in a `u` pattern a pair is one character outside this range. JSON writes
 * one as an escape the runner's reader refuses.
 */
export const LONE_SURROGATE = /[\uD800-\uDFFF]/gu
/** How Node's `child_process` starts a failed command's error message, before the command line. */
export const COMMAND_FAILED = 'Command failed: '
/** What separates a shell command line's words: only these blanks, not JavaScript's `\s`, which takes U+00A0 too. */
export const SHELL_BLANKS = /[ \t\n]+/u
/** A shell command line's leading `NAME=value`, which sets the program's environment, perhaps with a token. */
export const ENV_ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=/u
/**
 * A `NAME=value` that is one shell word as written: its value has no quotes, escapes, expansions or operators, which
 * could make it run on past the next white space.
 */
export const PLAIN_ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=[^\s'"\\`$(){};&|<>]*$/u
/**
 * A command line's word that can only be a program's name or path. Any other (`(TOKEN=…`, `{`, `$(…)`) is shell syntax
 * whose words can hold a token, so the command isn't named.
 */
export const PLAIN_PROGRAM = /^[\w./\\:+-]+$/u
/** The most characters a summary of an uncaught error keeps, as the Rust SDK's: a reason is one line someone reads. */
export const MAX_SUMMARY_CHARS = 1000
/**
 * Unicode's White_Space characters, where a summary may be cut: what ends a URL in running text for the runner's
 * credential redaction (Rust's `char::is_whitespace`). JavaScript's `\s` also takes U+FEFF, which can be inside a URL's
 * password.
 */
export const WHITE_SPACE = /\p{White_Space}/u
/** Maximum extraction JSON depth, counted from the document root as depth zero. */
export const MAX_EXTRACTION_DEPTH = 50
