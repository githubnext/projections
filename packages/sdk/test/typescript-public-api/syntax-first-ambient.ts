// Synthetic packages for what an ambient types package or module that isn't there leaves out
// (docs/design/typescript-public-api-syntax-first.md#ambient-types): a types package that adds to a global
// (`ErrorConstructor`), or a module that augments a dependency's (`declare module "@fixture/web"`), gives a declaration
// members, overloads or an inferred type it lacks without them, with no name left to mark. `AMBIENT_FIXTURES` are read
// once in each analysis, as `FIXTURES` are; `AMBIENT_COMPARISONS` are read twice and compared with api-compatibility, as
// `COMPARISONS` are. Each is read from a checkout that lends nothing but `typescript`, so nothing the revision doesn't
// install is installed.

import type {Comparison} from './syntax-first-review.ts'
import {installed, manifest, tsconfig, type Files, type Fixture} from './syntax-first.ts'

/** What the ambient types package adds: statics on every class that extends `Error`. Written for these fixtures. */
const statics = `interface ErrorConstructor {
  captureStackTrace(target: object): void
  stackTraceLimit: number
}
`

/**
 * A class and an interface whose bases reach a global (`Error`), which an ambient package can add to, and declarations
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

/** How a package asks for its ambient types package. */
type Asked =
  /** Its tsconfig lists it in `types`. */
  | 'listed'
  /** Its manifest declares it, and TypeScript includes it from the default type roots. */
  | 'declared'
  /** Its manifest declares it, and its tsconfig's `typeRoots` is the `node_modules/@types` it's installed in. */
  | 'rooted'
  /** Its manifest declares it, and its tsconfig's `typeRoots` is a directory of its own, where it isn't installed. */
  | 'elsewhere'

/** The package, with `index` as its entry point, asking for the ambient types package `types` as `asked` says. */
function pkg(asked: Asked, present: boolean, index = source, types = '@types/node', declarations = statics): Files {
  const directive = types.slice('@types/'.length)
  const declared = asked === 'listed' ? {} : {devDependencies: {[types]: '1.0.0'}}
  const options: Record<Asked, Record<string, unknown>> = {
    listed: {types: [directive]},
    declared: {},
    rooted: {typeRoots: ['./node_modules/@types']},
    elsewhere: {typeRoots: ['./types']},
  }
  return {
    'package.json': JSON.stringify({name: '@fixture/errors', type: 'module', ...declared}),
    'tsconfig.json': tsconfig(options[asked]),
    'src/index.ts': index,
    ...(present ? installed(types, declarations) : {}),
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

/** A checkout that lends nothing but `typescript`. */
const lent: Files = {}

/** What a revision without `@types/node` records missing. */
const node = ['types "node"']

/** What the declarations that reach `Error` record they reach, while something is missing. */
const reachingError = {Failure: ['Error'], FixtureError: ['Error'], 'FixtureError:constructor': ['Error', 'ErrorOptions']}

/** The static the ambient package adds, unknown rather than removed when it goes missing. */
const lostStatics = {
  '.:FixtureError:static:captureStackTrace': 'unknown',
  '.:FixtureError:static:stackTraceLimit': 'unknown',
} as const

/** A dependency whose `Request` another module augments. */
const web = installed('@fixture/web', 'export interface Request { url: string }\n')

/** A module that augments `@fixture/web`'s `Request` with `session`. */
const session = installed(
  'fixture-session',
  "import '@fixture/web'\ndeclare module '@fixture/web' {\n  interface Request { session: string }\n}\nexport {}\n",
)

/** A package that loads the augmenting module, and exports an interface extending the augmented `Request`. */
const augmented = (present: boolean): Files => ({
  'package.json': manifest('@fixture/app'),
  'tsconfig.json': tsconfig(),
  'src/index.ts':
    "import 'fixture-session'\nimport type {Request} from '@fixture/web'\nexport interface AppRequest extends Request { user: string }\n",
  ...web,
  ...(present ? session : {}),
})

/** An ambient package that adds an overload to a member a global already has (`PromiseLike`'s `then`). */
const overload = 'interface PromiseLike<T> {\n  then(label: string): PromiseLike<void>\n}\n'

/** An ambient package that adds an overload to a global function (`parseInt`), which changes what a call infers. */
const parsing = 'declare function parseInt(value: bigint): bigint\n'

export const AMBIENT_FIXTURES: readonly Fixture[] = [
  {
    id: 'ambient-types-installed',
    title: 'A class extends `Error`, and the ambient types package that adds statics to it is installed',
    files: pkg('listed', true),
    lent,
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': [...drawn, ...added]},
  },
  {
    id: 'listed-ambient-types-not-installed',
    title: "A class extends `Error`, and the ambient types package its tsconfig lists in `types` isn't installed",
    files: pkg('listed', false),
    lent,
    // The checked analysis fails on the missing `types` entry (TS2688).
    checked: 'fails',
    syntaxFirst: 'extracts',
    ids: {'.': drawn},
    missingAmbient: node,
    ambient: reachingError,
  },
  {
    id: 'declared-ambient-types-not-installed',
    title: "A class extends `Error`, and the ambient types package its manifest declares isn't installed",
    files: pkg('declared', false),
    lent,
    // A manifest's missing package isn't an error to TypeScript: the checked analysis extracts, and records it too.
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': drawn},
    missingAmbient: node,
    ambient: reachingError,
  },
  {
    id: 'scoped-ambient-types-installed',
    title: 'A scoped ambient types package (`@types/fixture__errors`) is installed: nothing is missing',
    files: pkg('declared', true, source, '@types/fixture__errors'),
    lent,
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': [...drawn, ...added]},
  },
  {
    id: 'ambient-types-outside-the-type-roots',
    title: "The manifest declares an ambient types package the tsconfig's `typeRoots` don't reach: TypeScript wouldn't include it",
    files: pkg('elsewhere', false),
    lent,
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': drawn},
  },
  {
    id: 'augmenting-module-missing',
    title: "A module that augments a dependency's `Request` isn't installed",
    files: augmented(false),
    lent,
    // An import for its side effects alone that doesn't resolve isn't an error to TypeScript: checked extracts it too.
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': ['AppRequest', 'AppRequest:instance:url', 'AppRequest:instance:user']},
    missingAmbient: ['import("fixture-session")'],
    ambient: {AppRequest: ['Request']},
  },
]

export const AMBIENT_COMPARISONS: readonly Comparison[] = [
  {
    id: 'listed-ambient-types-go-missing',
    title: "The ambient types package the tsconfig lists stops being installed: what it added isn't removed",
    before: pkg('listed', true),
    after: pkg('listed', false),
    lent,
    changes: lostStatics,
  },
  {
    id: 'declared-ambient-types-go-missing',
    title: "The ambient types package the manifest declares stops being installed: what it added isn't removed, read either way",
    before: pkg('declared', true),
    after: pkg('declared', false),
    lent,
    modes: ['checked', 'syntax-first'],
    changes: lostStatics,
  },
  {
    id: 'rooted-ambient-types-go-missing',
    title: "With `typeRoots` naming `node_modules/@types`, the ambient types package stops being installed: what it added isn't removed",
    before: pkg('rooted', true),
    after: pkg('rooted', false),
    lent,
    changes: lostStatics,
  },
  {
    id: 'scoped-ambient-types-go-missing',
    title: "A scoped ambient types package (`@types/fixture__errors`) stops being installed: what it added isn't removed",
    before: pkg('declared', true, source, '@types/fixture__errors'),
    after: pkg('declared', false, source, '@types/fixture__errors'),
    lent,
    changes: lostStatics,
  },
  {
    id: 'member-removed-beside-a-scoped-ambient-types-package',
    title: 'A member is removed while a scoped ambient types package is installed on both sides: it is removed',
    before: pkg('declared', true, source, '@types/fixture__errors'),
    after: pkg('declared', true, source.replace("  readonly code: string = 'E_FIXTURE'\n", ''), '@types/fixture__errors'),
    lent,
    changes: {'.:FixtureError:instance:code': 'breaking'},
  },
  {
    id: 'members-removed-without-ambient-types',
    // Missing on both sides, what the ambient package would add is the same on both, so a member the source removes is
    // removed, unless its container reaches what that adds to (`FixtureError`, through `Error`), which may declare it.
    title: "Members removed, the ambient types package missing on both sides: removed, unless what's missing may declare them",
    before: pkg('listed', false),
    after: pkg(
      'listed',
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
  {
    id: 'augmenting-module-goes-missing',
    title: "The module that augments a dependency's `Request` stops being installed: the member it added isn't removed",
    before: augmented(true),
    after: augmented(false),
    lent,
    changes: {'.:AppRequest:instance:session': 'unknown'},
  },
  {
    id: 'overload-on-a-global-member-goes-missing',
    title: "The ambient types package that adds an overload to `PromiseLike`'s `then` stops being installed: the member isn't changed",
    before: pkg('declared', true, 'export interface Thenable extends PromiseLike<string> { label: string }\n', '@types/node', overload),
    after: pkg('declared', false, 'export interface Thenable extends PromiseLike<string> { label: string }\n', '@types/node', overload),
    lent,
    changes: {'.:Thenable:instance:then': 'unknown'},
  },
  {
    id: 'inferred-type-from-an-ambient-overload',
    title: 'The ambient types package that adds an overload a function call infers its type from stops being installed',
    before: pkg('declared', true, 'export function parse(value: bigint) {\n  return parseInt(value)\n}\n', '@types/node', parsing),
    after: pkg('declared', false, 'export function parse(value: bigint) {\n  return parseInt(value)\n}\n', '@types/node', parsing),
    lent,
    changes: {'.:parse': 'unknown'},
  },
  {
    id: 'read-by-different-analyses',
    // Joe Feser's first review point: checked records `B`'s base as `A<B>`, syntax first as written, `A`.
    title:
      "An unchanged class read checked, then syntax first: its base's text differs, compatible, not breaking; a member removed is removed",
    before: {
      'package.json': manifest('@fixture/classes'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': 'export class A { x = 1 }\nexport class B extends A {}\n',
    },
    after: {
      'package.json': manifest('@fixture/classes'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': 'export class A {}\nexport class B extends A {}\n',
    },
    mixed: true,
    // `B`'s base compares as the checker writes it either way, so only its text differs.
    changes: {'.:A:instance:x': 'breaking', '.:B': 'compatible', '.:B:instance:x': 'breaking'},
  },
]
