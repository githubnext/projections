// Node's subpath patterns (`"./*": "./src/*.ts"`) as the TypeScript API extractor matches them against files.
// The Rust statement of these rules (`src/manifest`), which `projections explore` calls, runs the same cases
// (conformance/manifest.json).

/** Directories of tests and tooling, whose files a pattern doesn't expose as API. */
const TOOLING = new Set(['test', 'tests', '__tests__', 'spec', 'specs', 'e2e', 'scripts', 'script', 'examples', 'fixtures', 'bench'])

/**
 * The text the `*`s of `pattern` stand for in `file`, both `/`-separated, if it matches. As in Node's subpath patterns,
 * every `*` stands for the same text, which may span directories.
 */
export function patternMatch(pattern: string, file: string): string | undefined {
  const pieces = pattern.split('*')
  if (pieces.length < 2) return undefined
  const [first, last] = [pieces[0] ?? '', pieces.at(-1) ?? '']
  const fixed = pieces.join('').length
  if (file.length <= fixed || !file.startsWith(first) || !file.endsWith(last)) return undefined
  const extra = file.length - fixed
  if (extra % (pieces.length - 1)) return undefined
  const star = file.slice(first.length, first.length + extra / (pieces.length - 1))
  return pieces.join(star) === file ? star : undefined
}

/**
 * Whether a file a pattern matched is one the package exposes: not a test, nor in a tests or tooling directory below
 * the directory the pattern's fixed start names, nor a declaration file a pattern of sources (`*.ts`) caught.
 */
export function exposed(pattern: string, file: string): boolean {
  const start = pattern.slice(0, pattern.indexOf('*'))
  const directories = file
    .slice(start.lastIndexOf('/') + 1)
    .split('/')
    .slice(0, -1)
  const name = file.slice(file.lastIndexOf('/') + 1)
  const test = /\.(?:test|spec)\./u.test(name) || directories.some(directory => TOOLING.has(directory))
  return !test && (!/\.d\.[cm]?ts$/u.test(file) || /\.d\.[cm]?ts$/u.test(pattern))
}
