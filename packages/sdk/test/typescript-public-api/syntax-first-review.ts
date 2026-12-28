// Synthetic packages for what Joe Feser's review of the syntax-first analysis found
// (docs/design/typescript-public-api-syntax-first.md#review), written from the cases in it: syntax first writes what
// it can't resolve as uncertain rather than as an API change. `REVIEW_FIXTURES` are read once in each analysis, as
// `FIXTURES` are; `COMPARISONS` are read twice, before and after a change, and compared with api-compatibility.

import type {AnalysisMode, Json} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {installed, manifest, tsconfig, type Files, type Fixture} from './syntax-first.ts'

/** A finding's level, as api-compatibility classifies a change. */
export type Level = 'breaking' | 'additive' | 'compatible' | 'unknown'

/** Two revisions of a package, each read the same way, and how api-compatibility classifies every change between them. */
export interface Comparison {
  /** Its name, in kebab case. */
  readonly id: string
  /** What it checks, in a few words. */
  readonly title: string
  readonly before: Files
  readonly after: Files
  /** The definition's inputs; by default, the entry point `src/index.ts` as `.`. */
  readonly inputs?: Record<string, Json>
  /** The analyses that read both sides, each on its own; syntax first alone by default. */
  readonly modes?: readonly AnalysisMode[]
  /** Whether the before side is read checked and the after side syntax first, as across a switch between them. */
  readonly mixed?: boolean
  /**
   * `contract.native` facts left out of the before side, as an extraction from before they were recorded writes it:
   * evidence on one side only says nothing.
   */
  readonly older?: readonly string[]
  /** Files of the checkout that lends both sides their `node_modules` where they have none; the repository's by default. */
  readonly lent?: Files
  /** Every entity that changed, by its ID after the package (`.:Box:instance:id`), with its level: nothing else changes. */
  readonly changes: Readonly<Record<string, Level>>
}

/** A package with one entry point, `src/index.ts`, and these other files. */
const pkg = (name: string, index: string, rest: Files = {}): Files => ({
  'package.json': manifest(name),
  'tsconfig.json': tsconfig(),
  'src/index.ts': index,
  ...rest,
})

const predicates = `export interface User { name: string }
export type Guard = (x: unknown) => x is User
export type Query = <T = unknown>(sql: string) => Promise<any>
export type Assert = (x: unknown) => asserts x is User
export interface Api {
  check<T extends User = User>(value: unknown): value is T
}
export type Shape = { get size(): number; tag: string }
`

/** A dependency that gives `Base` its members and exports a unique symbol `key`. */
const dependency = installed('@fixture/base', 'export interface Base { id: string }\nexport declare const key: unique symbol\n')

const inherited = (required: boolean): string => `import type {Base} from '@fixture/base'
export interface Box extends Base { ok: number }
export function make(box: Box, label${required ? '' : '?'}: string): void {}
`

const keyed = `import {key} from '@fixture/base'
export interface API { [key](): void; name: string }
export interface Reader { get [key](): string }
export class Store {
  get [key](): string { return '' }
  set [key](value: string) {}
}
`

/** `export {… as Client} from './missing.js'`, as `clause` writes it. */
const renamed = (clause: string): string => `export ${clause} from './missing.js'\nexport const ok = 1\n`

const dual: Files = {
  'package.json': JSON.stringify({
    name: '@fixture/dual',
    type: 'module',
    exports: {'.': {import: './src/index.ts', require: './src/index.cts'}},
  }),
  'tsconfig.json': tsconfig(),
  'src/index.ts': "export {Client} from './generated-esm.js'\n",
  'src/index.cts': "export {Client} from './generated-cjs.cjs'\n",
}

/** An index that re-exports `Client` from a module the wildcard subpath reaches, which re-exports it from a generated one. */
const wildcard = (generated: boolean): Files => ({
  'package.json': JSON.stringify({name: '@fixture/wild', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
  'tsconfig.json': tsconfig(),
  'src/index.ts': "export {Client} from './client.js'\n",
  'src/client.ts': "export {Client} from './generated.js'\n",
  ...(generated ? {'src/generated.ts': 'export class Client {}\n'} : {}),
})

export const REVIEW_FIXTURES: readonly Fixture[] = [
  {
    id: 'predicates-and-own-type-parameters',
    title: "Type predicates and a signature's own type parameters, written as declared",
    files: pkg('@fixture/guards', predicates),
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['Api', 'Api:instance:check', 'Assert', 'Guard', 'Query', 'Shape', 'User', 'User:instance:name'],
    },
    signatures: {
      Guard: 'type Guard = (x: unknown) => x is User',
      Query: 'type Query = <T = unknown>(sql: string) => Promise<any>',
    },
    sameAsChecked: ['Api:instance:check', 'Assert', 'Guard', 'Query', 'Shape'],
  },
  {
    id: 'base-from-a-missing-dependency',
    title: "An interface extends a type from a dependency that isn't installed",
    files: pkg('@fixture/box', inherited(true)),
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("@fixture/base")'],
    ids: {'.': ['Box', 'Box:instance:ok', 'make']},
    marked: {Box: ['Base']},
  },
  {
    id: 'key-from-a-missing-dependency',
    title: "A member keyed by a unique symbol from a dependency that isn't installed",
    files: pkg('@fixture/keyed', keyed),
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("@fixture/base")'],
    // By its key as written, as with the dependency, never an index signature; a getter as a property it reads, a
    // setter beside it making it writable.
    ids: {
      '.': [
        'API',
        'API:instance:[ key ]',
        'API:instance:name',
        'Reader',
        'Reader:instance:[ key ]',
        'Store',
        'Store:constructor',
        'Store:instance:[ key ]',
      ],
    },
    marked: {'API:instance:[ key ]': ['key'], 'Reader:instance:[ key ]': ['key'], 'Store:instance:[ key ]': ['key']},
    signatures: {
      'API:instance:[ key ]': '[ key ](): void',
      'Reader:instance:[ key ]': 'readonly [ key ]: string',
      'Store:instance:[ key ]': '[ key ]: string',
    },
  },
  {
    id: 'mapped-base-from-a-missing-dependency',
    title: "An interface extends a mapped type whose keys come from a dependency that isn't installed",
    files: pkg(
      '@fixture/labels',
      `import type {Names} from '@fixture/base'
type Mapped = { [K in Names]: string }
export interface Labels extends Mapped { own: string }
`,
    ),
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("@fixture/base")'],
    ids: {'.': ['Labels', 'Labels:instance:own']},
    marked: {Labels: ['Names']},
  },
  {
    id: 'renamed-re-export-from-a-missing-module',
    title: "A re-export renames what a module that doesn't exist exports",
    files: pkg('@fixture/renamed', renamed('{Original as Client}')),
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("./src/missing.js")'],
    ids: {'.': ['Client', 'ok']},
    marked: {Client: ['import("./missing.js").Original']},
  },
  {
    id: 'format-targets-from-missing-modules',
    title: "The `import` and `require` targets each re-export from a module that doesn't exist",
    files: dual,
    inputs: {},
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("./src/generated-cjs.cjs")', 'import("./src/generated-esm.js")'],
    ids: {'.': ['Client']},
    marked: {Client: ['import("./generated-cjs.cjs").Client', 'import("./generated-esm.js").Client']},
  },
  {
    id: 'wildcard-re-export-before-generation',
    title: "A wildcard subpath reaches a re-export from a module that isn't generated",
    files: wildcard(false),
    inputs: {},
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("./src/generated.js")'],
    // Reported where it is once generated: at the root alone.
    ids: {'.': ['Client']},
    marked: {Client: ['import("./generated.js").Client']},
  },
  {
    id: 'class-extends-a-local-class',
    title: 'A class extends another the package exports',
    files: pkg('@fixture/classes', 'export class A {}\nexport class B extends A {}\n'),
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': ['A', 'A:constructor', 'B', 'B:constructor']},
  },
]

/** A dependency a package re-exports from and names through a namespace import. */
const exporting = installed(
  '@fixture/dep',
  'export interface Options { port: number }\nexport declare class Client { connect(): void }\nexport type Id = string\n',
)

/** A package that re-exports from `@fixture/dep`, with it installed or not, as `index` does. */
const reexporting = (index: string, present: boolean): Files => pkg('@fixture/reexports', index, present ? exporting : {})

export const COMPARISONS: readonly Comparison[] = [
  {
    id: 'dependency-behind-a-re-export-goes-missing',
    title: "The dependency a class is re-exported from stops being installed: its members aren't removed",
    before: reexporting("export {Client} from '@fixture/dep'\n", true),
    after: reexporting("export {Client} from '@fixture/dep'\n", false),
    lent: {},
    changes: {'.:Client': 'unknown', '.:Client:constructor': 'unknown', '.:Client:instance:connect': 'unknown'},
  },
  {
    id: 'dependency-behind-a-star-export-goes-missing',
    title: "The dependency an `export *` stands for stops being installed: what it gave isn't removed, read either way round",
    before: reexporting("export * from '@fixture/dep'\nexport const ok = 1\n", true),
    after: reexporting("export * from '@fixture/dep'\nexport const ok = 1\n", false),
    lent: {},
    changes: {
      '.:* from "@fixture/dep"': 'unknown',
      '.:Client': 'unknown',
      '.:Client:constructor': 'unknown',
      '.:Client:instance:connect': 'unknown',
      '.:Id': 'unknown',
      '.:Options': 'unknown',
      '.:Options:instance:port': 'unknown',
    },
  },
  {
    id: 'base-through-a-namespace-import-goes-missing',
    title: "The dependency a base is named from through a namespace import (`D.Options`) stops being installed: the base isn't lost",
    before: reexporting("import type * as D from '@fixture/dep'\nexport interface W extends D.Options {}\n", true),
    after: reexporting("import type * as D from '@fixture/dep'\nexport interface W extends D.Options {}\n", false),
    lent: {},
    changes: {'.:W': 'unknown', '.:W:instance:port': 'unknown'},
  },
  {
    id: 'predicate-and-type-parameter-removed',
    // Code narrowing with the predicate (TS18046) or passing the type argument (TS2558) fails. The rules don't
    // classify a function type's text yet, so it's unknown, read either way: never compatible, as when syntax first
    // wrote neither.
    title: 'A type predicate and a type parameter removed: unknown, as checked reads it',
    before: pkg('@fixture/guards', predicates),
    after: pkg(
      '@fixture/guards',
      predicates.replace('(x: unknown) => x is User', '(x: unknown) => boolean').replace('<T = unknown>(sql', '(sql'),
    ),
    modes: ['checked', 'syntax-first'],
    changes: {'.:Guard': 'unknown', '.:Query': 'unknown'},
  },
  {
    id: 'dependency-supplying-a-base-removed',
    title: "The dependency that supplies a base goes missing: an inherited member isn't removed, a new required parameter breaks",
    before: pkg('@fixture/box', inherited(false), dependency),
    after: pkg('@fixture/box', inherited(true)),
    changes: {'.:Box': 'unknown', '.:Box:instance:id': 'unknown', '.:make': 'breaking'},
  },
  {
    id: 'inherited-member-removed',
    title: 'A member a base gives is removed from it, every base resolving: removed',
    before: pkg('@fixture/box', inherited(true), dependency),
    after: pkg(
      '@fixture/box',
      inherited(true),
      installed('@fixture/base', 'export interface Base {}\nexport declare const key: unique symbol\n'),
    ),
    changes: {'.:Box:instance:id': 'breaking'},
  },
  {
    id: 'dependency-supplying-a-key-removed',
    title: 'The dependency that supplies a unique symbol key goes missing: the member is uncertain, no index is added',
    before: pkg('@fixture/keyed', keyed, dependency),
    after: pkg('@fixture/keyed', keyed),
    changes: {'.:API:instance:[ key ]': 'unknown', '.:Reader:instance:[ key ]': 'unknown', '.:Store:instance:[ key ]': 'unknown'},
  },
  {
    id: 'requested-name-changed',
    title: "What a re-export asks a module that doesn't exist for changes, under the same public name",
    before: pkg('@fixture/renamed', renamed('{Original as Client}')),
    after: pkg('@fixture/renamed', renamed('{Other as Client}')),
    changes: {'.:Client': 'unknown'},
  },
  {
    id: 'type-only-re-export',
    title: "A re-export from a module that doesn't exist becomes type-only",
    before: pkg('@fixture/renamed', renamed('{Original as Client}')),
    after: pkg('@fixture/renamed', renamed('type {Original as Client}')),
    changes: {'.:Client': 'unknown'},
  },
  {
    id: 'generated-behind-a-wildcard',
    title: 'The generated module appears: what the root exports resolves, and no wildcard subpath loses it',
    before: wildcard(false),
    after: wildcard(true),
    inputs: {},
    // What it is now may have been there all along: it is the generated module's.
    changes: {'.:Client': 'unknown', '.:Client:constructor': 'unknown'},
  },
  {
    id: 'evidence-from-an-older-extraction',
    title: "An extraction from before syntax first recorded bases and origins: an unchanged declaration doesn't change",
    before: pkg('@fixture/box', `${inherited(true)}${renamed('{Original as Client}')}`),
    after: pkg('@fixture/box', `${inherited(true)}${renamed('{Original as Client}')}`),
    older: ['incomplete', 'origins'],
    changes: {},
  },
  {
    id: 'extends-removed',
    title: 'A class no longer extends another: breaking, read either way',
    before: pkg('@fixture/classes', 'export class A {}\nexport class B extends A {}\n'),
    after: pkg('@fixture/classes', 'export class A {}\nexport class B {}\n'),
    modes: ['checked', 'syntax-first'],
    changes: {'.:B': 'breaking'},
  },
]
