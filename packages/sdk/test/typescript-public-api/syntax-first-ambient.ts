// Synthetic packages for ambient types that aren't installed (docs/design/typescript-public-api-syntax-first.md#ambient-types):
// a types package that adds to a global (`ErrorConstructor`) gives a class extending `Error` statics it lacks without
// that package, with no name left to mark. `AMBIENT_FIXTURES` are read once in each analysis, as `FIXTURES` are;
// `AMBIENT_COMPARISONS` are read twice and compared with api-compatibility, as `COMPARISONS` are.

import type {Comparison} from './syntax-first-review.ts'
import {installed, tsconfig, type Files, type Fixture} from './syntax-first.ts'

/** What the ambient types package adds: statics on every class that extends `Error`. Written for this fixture. */
const ambient = installed(
  '@types/node',
  `interface ErrorConstructor {
  captureStackTrace(target: object): void
  stackTraceLimit: number
}
`,
)

/**
 * A class and an interface whose bases reach a global (`Error`), which the ambient package can add to, and declarations
 * whose bases can't reach one, which it can't: a global type alias (`Readonly`) can't be added to.
 */
const source = `export class FixtureError extends Error {
  readonly code: string = 'E_FIXTURE'
}
export interface Failure extends Error { code: string }
export class Local {}
export class Derived extends Local {}
export interface Options { name: string }
export interface Frozen extends Readonly<Options> {}
export function fail(options: Options): FixtureError {
  return new FixtureError(options.name)
}
`

/**
 * The package, with `index` as its entry point: its tsconfig lists the ambient package in `types` (`listed`), or doesn't
 * and its manifest declares it, which TypeScript then includes as installed; installed or not.
 */
function pkg(listed: boolean, present: boolean, index = source): Files {
  const manifest = {name: '@fixture/errors', type: 'module', ...(listed ? {} : {devDependencies: {'@types/node': '1.0.0'}})}
  return {
    'package.json': JSON.stringify(manifest),
    'tsconfig.json': tsconfig(listed ? {types: ['node']} : {}),
    'src/index.ts': index,
    ...(present ? ambient : {}),
  }
}

/** Every entity, without what the ambient package adds. */
const drawn = [
  'Derived',
  'Derived:constructor',
  'Failure',
  'Failure:instance:cause',
  'Failure:instance:code',
  'Failure:instance:message',
  'Failure:instance:name',
  'Failure:instance:stack',
  'FixtureError',
  'FixtureError:constructor',
  'FixtureError:instance:cause',
  'FixtureError:instance:code',
  'FixtureError:instance:message',
  'FixtureError:instance:name',
  'FixtureError:instance:stack',
  'Frozen',
  'Frozen:instance:name',
  'Local',
  'Local:constructor',
  'Options',
  'Options:instance:name',
  'fail',
]

/** What the ambient package adds: statics of the class extending `Error`. */
const added = ['FixtureError:static:captureStackTrace', 'FixtureError:static:stackTraceLimit']

/** A checkout that lends nothing but `typescript`, so nothing the revision doesn't install is installed. */
const lent: Files = {}

/** The mark of a declaration whose bases reach a global that the missing `types "node"` could add to. */
const missing = ['types "node"']

export const AMBIENT_FIXTURES: readonly Fixture[] = [
  {
    id: 'ambient-types-installed',
    title: 'A class extends `Error`, and the ambient types package that adds statics to it is installed',
    files: pkg(true, true),
    lent,
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': [...drawn, ...added]},
  },
  {
    id: 'listed-ambient-types-not-installed',
    title: "A class extends `Error`, and the ambient types package its tsconfig lists in `types` isn't installed",
    files: pkg(true, false),
    lent,
    // The checked analysis fails on the missing `types` entry (TS2688); a manifest's isn't an error, so it extracts.
    checked: 'fails',
    syntaxFirst: 'extracts',
    ids: {'.': drawn},
    marked: {Failure: missing, FixtureError: missing},
  },
  {
    id: 'declared-ambient-types-not-installed',
    title: "A class extends `Error`, and the ambient types package its manifest declares isn't installed",
    files: pkg(false, false),
    lent,
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': drawn},
    marked: {Failure: missing, FixtureError: missing},
  },
]

export const AMBIENT_COMPARISONS: readonly Comparison[] = [
  {
    id: 'listed-ambient-types-go-missing',
    title: "The ambient types package the tsconfig lists stops being installed: what it added isn't removed",
    before: pkg(true, true),
    after: pkg(true, false),
    lent,
    changes: {
      '.:Failure': 'unknown',
      '.:FixtureError': 'unknown',
      '.:FixtureError:static:captureStackTrace': 'unknown',
      '.:FixtureError:static:stackTraceLimit': 'unknown',
    },
  },
  {
    id: 'declared-ambient-types-go-missing',
    title: "The ambient types package the manifest declares stops being installed: what it added isn't removed",
    before: pkg(false, true),
    after: pkg(false, false),
    lent,
    changes: {
      '.:Failure': 'unknown',
      '.:FixtureError': 'unknown',
      '.:FixtureError:static:captureStackTrace': 'unknown',
      '.:FixtureError:static:stackTraceLimit': 'unknown',
    },
  },
  {
    id: 'members-removed-without-ambient-types',
    // The ambient types package could add `code` to `Error`, so whether the class still has it can't be told; nothing
    // can add `name` to `Options`, or to `Frozen` through the global alias `Readonly`.
    title: 'Members removed, the ambient types package missing on both sides: unknown where it could add them, else removed',
    before: pkg(true, false),
    after: pkg(
      true,
      false,
      source
        .replace("  readonly code: string = 'E_FIXTURE'\n", '')
        .replace('export interface Options { name: string }', 'export interface Options {}'),
    ),
    lent,
    changes: {
      '.:FixtureError:instance:code': 'unknown',
      '.:Frozen:instance:name': 'breaking',
      '.:Options:instance:name': 'breaking',
    },
  },
]
