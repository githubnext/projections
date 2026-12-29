// Synthetic packages built to make syntax first give a verdict that checked wouldn't
// (docs/design/typescript-public-api-syntax-first.md#every-known-problem-case): a false breaking,
// compatible or additive verdict, or a change missed. Each is compared with api-compatibility as `COMPARISONS` are,
// from a checkout that lends nothing but `typescript`, and gives what checked gives with everything installed, or
// `unknown`.

import type {Json} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import type {Comparison} from './syntax-first-review.ts'
import {installed, manifest, tsconfig, type Files, type Fixture} from './syntax-first.ts'

/** A checkout that lends nothing but `typescript`. */
const lent: Files = {}

/** A package whose entry point is `file`, with these other files. */
const pkg = (index: string, rest: Files = {}, file = 'src/index.ts', options: Record<string, unknown> = {}): Files => ({
  'package.json': manifest('@fixture/hunt'),
  'tsconfig.json': tsconfig(options),
  [file]: index,
  ...rest,
})

/** The inputs reading `file` as the entry point. */
const entry = (file: string): Record<string, Json> => ({entrypoints: {'.': file}})

/** The dependency `dep`, installed with these declarations. */
const dep = (declarations: string): Files => installed('dep', declarations)

/** The same package before and after, with `dep` installed before and not after: nothing in the source changed. */
function lost(
  id: string,
  title: string,
  index: string,
  declarations: string,
  changes: Comparison['changes'],
  rest: Files = {},
): Comparison {
  return {id, title, before: pkg(index, {...rest, ...dep(declarations)}), after: pkg(index, rest), lent, changes}
}

/** A source change with `dep` missing on both sides. */
function missing(id: string, title: string, before: string, after: string, changes: Comparison['changes']): Comparison {
  return {id, title, before: pkg(before), after: pkg(after), lent, changes}
}

export const HUNT_FIXTURES: readonly Fixture[] = [
  {
    id: 'one-format-target-not-generated',
    title: "The `import` target's re-export resolves and the `require` target's isn't generated: one export, no conflict",
    files: {
      'package.json': JSON.stringify({
        name: '@fixture/dual',
        type: 'module',
        exports: {'.': {import: './src/index.ts', require: './src/index.cts'}},
      }),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export {Client} from './generated-esm.js'\n",
      'src/index.cts': "export {Client} from './generated-cjs.cjs'\n",
      'src/generated-esm.ts': 'export class Client {}\n',
    },
    inputs: {},
    lent,
    checked: 'fails',
    syntaxFirst: 'extracts',
    ids: {'.': ['Client', 'Client:constructor']},
    missingAmbient: ['import("./src/generated-cjs.cjs")'],
    // A module of the package's own is missing, which may add to its own declarations.
    ambient: {Client: ['Client']},
  },
]

export const HUNT_COMPARISONS: readonly Comparison[] = [
  {
    id: 'alias-text-the-same-target-changed',
    title: 'Everything installed, an unexported alias a parameter names changes from `string` to `number`: breaking',
    before: pkg('type Id = string\ndeclare function f(x: Id): void\nexport {f}\n', {}, 'src/index.d.ts'),
    after: pkg('type Id = number\ndeclare function f(x: Id): void\nexport {f}\n', {}, 'src/index.d.ts'),
    inputs: entry('src/index.d.ts'),
    lent,
    changes: {'.:f': 'breaking'},
  },
  {
    id: 'generic-default-through-an-alias-changed',
    title: "Everything installed, an unexported alias a type parameter's default names changes: breaking",
    before: pkg('type Id = string\ninterface Box<T = Id> { x: T }\nexport {Box}\n', {}, 'src/index.d.ts'),
    after: pkg('type Id = number\ninterface Box<T = Id> { x: T }\nexport {Box}\n', {}, 'src/index.d.ts'),
    inputs: entry('src/index.d.ts'),
    lent,
    changes: {'.:Box': 'breaking'},
  },
  {
    id: 'base-spelled-with-its-default',
    title: 'Everything installed, a base spelled with the argument its default gives (`I` to `I<string>`): not a lost base',
    before: pkg('export interface I<T = string> { x: T }\nexport interface A extends I {}\nexport class C extends Array<number> {}\n'),
    after: pkg(
      'export interface I<T = string> { x: T }\nexport interface A extends I<string> {}\nexport class C extends Array<0x10 extends 16 ? number : never> {}\n',
    ),
    lent,
    changes: {'.:A': 'compatible'},
  },
  missing(
    'conditional-over-a-name-that-did-not-resolve',
    "A conditional type over a name that didn't resolve changes its arms: unknown, not additive",
    "import type {X} from 'dep'\ntype T = X extends string ? 1 : 2\nexport declare function f(x: T): void\n",
    "import type {X} from 'dep'\ntype T = X extends string ? 2 : 1 | 3\nexport declare function f(x: T): void\n",
    {'.:f': 'unknown'},
  ),
  lost(
    'callable-annotation-goes-missing',
    "A variable typed by a callable interface whose dependency stops being installed isn't a function turned variable",
    "import type {Handler} from 'dep'\nexport declare const api: Handler\n",
    'export interface Handler { (s: string): void }\n',
    {'.:api': 'unknown'},
  ),
  lost(
    'base-with-a-constructor-and-private-member-goes-missing',
    "A class extends a dependency's class with a constructor and a private member, and the dependency goes missing",
    "import {Base} from 'dep'\nexport class A extends Base {}\n",
    'export declare class Base {\n  private brand: string\n  constructor(x: string)\n}\n',
    {'.:A': 'unknown', '.:A:constructor': 'unknown'},
  ),
  lost(
    'base-through-an-import-type-or-a-value-goes-missing',
    "A base named through an import type, or a value alias, whose dependency goes missing: its members aren't removed",
    "import {Base} from 'dep'\ntype B = import('dep').Base\nexport interface A extends B {}\nconst Parent = Base\nexport class P extends Parent {}\n",
    'export declare class Base { a: number }\n',
    {'.:A': 'unknown', '.:A:instance:a': 'unknown', '.:P': 'unknown', '.:P:instance:a': 'unknown'},
  ),
  lost(
    'base-argument-goes-missing',
    "A base's argument names a value whose dependency goes missing (`I<typeof str>`): not a lost base",
    "import {str} from 'dep'\nexport interface I<T> { v: T }\nexport interface C extends I<typeof str> {}\nexport interface D<T = typeof str> { v: T }\n",
    "export declare const str: 'foo'\n",
    {'.:C': 'unknown', '.:C:instance:v': 'unknown', '.:D': 'unknown', '.:D:instance:v': 'unknown'},
  ),
  lost(
    'literal-key-goes-missing',
    "A member keyed by a dependency's literal constant (`[key]` for `foo`) whose dependency goes missing: neither removed nor added",
    "import {key, sym} from 'dep'\nexport interface A { [key]: number }\nexport interface O { [sym](x: number): void; [sym](x: string): void }\nexport class K { private [sym] = 1 }\n",
    "export declare const key: 'foo'\nexport declare const sym: unique symbol\n",
    {'.:A:instance:[ key ]': 'unknown', '.:A:instance:foo': 'unknown', '.:K': 'unknown', '.:O:instance:[ sym ]': 'unknown'},
  ),
  {
    id: 'export-equals-goes-missing',
    title: "`export = Lib` of a dependency that stops being installed: what it forwards isn't removed",
    before: pkg(
      "import Lib = require('dep')\nexport = Lib\n",
      dep('export declare function f(x: string): void\nexport declare const value: string\n'),
      'src/index.cts',
    ),
    after: pkg("import Lib = require('dep')\nexport = Lib\n", {}, 'src/index.cts'),
    inputs: entry('src/index.cts'),
    lent,
    changes: {'.:* from "dep"': 'unknown', '.:f': 'unknown', '.:value': 'unknown'},
  },
  {
    id: 're-exported-interface-loses-its-augmentation',
    title: "A dependency's interface re-exported as it is, whose augmenting module stops being installed: the member isn't removed",
    before: pkg("import 'aug'\nexport {Req} from 'web'\n", {
      ...installed('web', 'export interface Req { url: string }\n'),
      ...installed('aug', "import 'web'\ndeclare module 'web' {\n  interface Req { session: string }\n}\nexport {}\n"),
    }),
    after: pkg("import 'aug'\nexport {Req} from 'web'\n", installed('web', 'export interface Req { url: string }\n')),
    lent,
    changes: {'.:Req:instance:session': 'unknown'},
  },
  {
    id: 'local-augmentation-not-generated',
    title: "A generated module that augments the package's own interface isn't generated: the member isn't removed",
    before: pkg("import './generated.js'\nexport interface A {}\n", {
      'src/generated.ts': "import './index.js'\ndeclare module './index.js' {\n  interface A { x: string }\n}\n",
    }),
    after: pkg("import './generated.js'\nexport interface A {}\n"),
    lent,
    changes: {'.:A:instance:x': 'unknown'},
  },
  lost(
    'global-augmentation-through-an-import-type-goes-missing',
    "A module loaded only by an import type, which augments `Error`, stops being installed: the member isn't removed",
    "type M = import('dep').M\nexport interface A extends Error {}\n",
    'export interface M {}\ndeclare global {\n  interface Error { extra: number }\n}\n',
    {'.:A:instance:extra': 'unknown'},
  ),
  lost(
    'inferred-parameter-and-binding-go-missing',
    "A parameter's default and a destructured name infer from an overload a missing module adds: unknown",
    "import 'dep'\nexport function f(x = parseInt('1')): void {}\nexport const {v} = {v: parseInt('1')}\n",
    "declare global {\n  function parseInt(s: '1'): 'one'\n}\nexport {}\n",
    {'.:f': 'unknown', '.:v': 'unknown'},
  ),
  {
    id: 'wildcard-re-exports-of-a-missing-dependency',
    title: 'Two modules a wildcard subpath reaches re-export the same class, whose dependency goes missing: not added there',
    before: {
      'package.json': JSON.stringify({name: '@fixture/wild', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export {A} from 'dep'\n",
      'src/a.ts': "export {A} from 'dep'\n",
      ...dep('export declare class A { a: number }\n'),
    },
    after: {
      'package.json': JSON.stringify({name: '@fixture/wild', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export {A} from 'dep'\n",
      'src/a.ts': "export {A} from 'dep'\n",
    },
    inputs: {},
    lent,
    changes: {'.:A': 'unknown', '.:A:constructor': 'unknown', '.:A:instance:a': 'unknown'},
  },
  missing(
    'imported-name-under-the-same-alias-changed',
    'What a name imported under the same local name asks for changes, its module missing: unknown, not unchanged',
    "import type {X as Local} from 'dep'\nexport function foo(x: Local): void {}\n",
    "import type {Y as Local} from 'dep'\nexport function foo(x: Local): void {}\n",
    {'.:foo': 'unknown'},
  ),
  missing(
    'default-export-of-an-import-changed',
    'A default export of an imported name changes what it imports, its module missing: unknown, not unchanged',
    "import {f as Local} from 'dep'\nexport default Local\n",
    "import {g as Local} from 'dep'\nexport default Local\n",
    {'.:default': 'unknown'},
  ),
  missing(
    'star-export-becomes-type-only',
    'An `export *` of a missing module becomes type-only: unknown, not unchanged',
    "export * from 'dep'\n",
    "export type * from 'dep'\n",
    {'.:* from "dep"': 'unknown'},
  ),
  {
    id: 'jsdoc-import-type-changed',
    title: "A JSDoc parameter's import type changes, its module missing: unknown, not unchanged",
    before: pkg('/** @param {import("dep").X} x */\nexport function test(x) {}\n', {}, 'src/index.js', {allowJs: true, checkJs: true}),
    after: pkg('/** @param {import("dep").Y} x */\nexport function test(x) {}\n', {}, 'src/index.js', {allowJs: true, checkJs: true}),
    inputs: entry('src/index.js'),
    lent,
    changes: {'.:test': 'unknown'},
  },
  missing(
    'inferred-from-another-overload',
    'An inferred constant calls another overload of a function whose module is missing: unknown, not unchanged',
    "import {get} from 'dep'\nexport const n = get(1)\n",
    "import {get} from 'dep'\nexport const n = get(2)\n",
    {'.:n': 'unknown'},
  ),
  lost(
    'companion-value-type-goes-missing',
    "A type's companion value typed by a dependency's class that goes missing: its statics aren't removed",
    "import {Base} from 'dep'\nexport interface Foo { x: string }\nexport declare const Foo: typeof Base\n",
    'export declare class Base {\n  static s: number\n  constructor()\n}\n',
    {
      '.:Foo': 'unknown',
      '.:Foo:constructor': 'unknown',
      '.:Foo:static:prototype': 'unknown',
      '.:Foo:static:s': 'unknown',
      '.:Foo:value': 'unknown',
    },
  ),
]

/** A module that adds an overload to `parseInt` and a member to `Error`, as an augmenting package does. */
const augmenting = "declare global {\n  function parseInt(s: '1'): 'one'\n  interface Error { extra: number }\n}\nexport {}\n"

/** The same package before and after, with `aug` installed before only. */
const unaugmented = (id: string, title: string, index: string, changes: Comparison['changes']): Comparison => ({
  id,
  title,
  before: pkg(index, installed('aug', augmenting)),
  after: pkg(index),
  lent,
  changes,
})

/** A source change with `aug` missing on both sides. */
const withoutAug = (id: string, title: string, before: string, after: string, changes: Comparison['changes']): Comparison => ({
  id,
  title,
  before: pkg(before),
  after: pkg(after),
  lent,
  changes,
})

/** A second group of cases hunted for: computations, inference and resolution behind what's missing. */
export const SECOND_HUNT_COMPARISONS: readonly Comparison[] = [
  missing(
    'conditional-through-an-interface-or-a-default',
    "A conditional type reads a name that didn't resolve through an interface's property or a default: unknown, not additive",
    "import type {X} from 'dep'\ninterface Wrap { x: X }\ntype T = Wrap['x'] extends string ? 1 : 2\nexport declare function f(x: T): void\ntype TT<U = X> = U extends string ? 1 : 2\ntype S = TT\nexport declare function g(): S\n",
    "import type {X} from 'dep'\ninterface Wrap { x: X }\ntype T = Wrap['x'] extends string ? 2 : 1 | 3\nexport declare function f(x: T): void\ntype TT<U = X> = U extends string ? 2 : 1\ntype S = TT\nexport declare function g(): S\n",
    {'.:f': 'unknown', '.:g': 'unknown'},
  ),
  withoutAug(
    'inferred-from-an-overload-missing-on-both-sides',
    'An ambient package that adds an overload is missing on both sides, and what infers from it changes: unknown',
    "import 'aug'\nconst v = parseInt('1')\nexport declare function f(): typeof v\nexport const n = parseInt('1')\nexport const m = parseInt('1')\n",
    "import 'aug'\nconst v = 1\nexport declare function f(): typeof v\nexport const n = parseInt('2')\nexport const m = 'one' as const\n",
    {'.:f': 'unknown', '.:m': 'unknown', '.:n': 'unknown'},
  ),
  {
    id: 'private-base-installed-again',
    title: "The dependency of a base with a private member is installed again: the class doesn't become nominal",
    before: pkg("import {Base} from 'dep'\nexport class A extends Base {}\n"),
    after: pkg("import {Base} from 'dep'\nexport class A extends Base {}\n", dep('export declare class Base { private x: string }\n')),
    lent,
    changes: {'.:A': 'unknown'},
  },
  lost(
    'computed-default-goes-missing',
    "A type parameter's default computed from what goes missing (`ReturnType<typeof fn>`, a conditional): unknown",
    "import type {X} from 'dep'\nimport {fn} from 'dep'\nexport interface C<T = ReturnType<typeof fn>> { v: T }\nexport interface D<T = X extends string ? 1 : 2> { v: T }\n",
    'export type X = string\nexport declare function fn(): void\n',
    {'.:C': 'unknown', '.:C:instance:v': 'unknown', '.:D': 'unknown', '.:D:instance:v': 'unknown'},
  ),
  lost(
    'inherited-key-goes-missing',
    "A base's member keyed by a dependency's symbol, the dependency going missing: no index is invented, nothing removed",
    "import {key} from 'dep'\ninterface B { [key]: string }\nexport interface A extends B {}\n",
    'export declare const key: unique symbol\n',
    {'.:A': 'unknown', '.:A:instance:[ key ]': 'unknown'},
  ),
  unaugmented(
    'annotations-and-functions-an-augmentation-reaches',
    "An augmenting package stops being installed: what annotations, a value base, a constructor's default and a function's overloads read from it is unknown",
    "import 'aug'\nexport declare function f(x: keyof Error): void\nexport interface P { x: keyof Error }\nexport interface Q<T = keyof Error> { v: T }\nconst Base = Error\nexport class R extends Base {}\nexport class S { constructor(x = parseInt('1')) {} }\nexport declare const p: typeof parseInt\n",
    {
      '.:P:instance:x': 'unknown',
      '.:Q': 'unknown',
      '.:Q:instance:v': 'unknown',
      '.:R': 'unknown',
      '.:R:instance:extra': 'unknown',
      '.:S:constructor': 'unknown',
      '.:f': 'unknown',
      '.:p': 'unknown',
    },
  ),
  {
    id: 're-exported-function-loses-an-overload',
    title: "A dependency's function re-exported as it is, whose augmenting module stops being installed: no overload is lost",
    before: pkg("import 'aug'\nexport {run} from 'web'\n", {
      ...installed('web', 'export declare function run(x: string): void\n'),
      ...installed('aug', "import 'web'\ndeclare module 'web' {\n  function run(x: number): void\n}\nexport {}\n"),
    }),
    after: pkg("import 'aug'\nexport {run} from 'web'\n", installed('web', 'export declare function run(x: string): void\n')),
    lent,
    changes: {'.:run': 'unknown'},
  },
  {
    id: 'generated-augmentation-through-a-path-alias',
    title: "A generated module the package loads through a `paths` alias, augmenting its own interface, isn't generated",
    before: pkg(
      "import '@gen/aug'\nexport interface A {}\n",
      {'src/gen.ts': "import './index.js'\ndeclare module './index.js' {\n  interface A { x: string }\n}\n"},
      'src/index.ts',
      {paths: {'@gen/aug': ['./src/gen.ts']}},
    ),
    after: pkg("import '@gen/aug'\nexport interface A {}\n", {}, 'src/index.ts', {paths: {'@gen/aug': ['./src/gen.ts']}}),
    lent,
    changes: {'.:A:instance:x': 'unknown'},
  },
  {
    id: 'same-spelling-in-two-directories',
    title: 'Two modules spelled the same in two directories, one generated before and neither after: they are two modules',
    before: pkg("import './a/index.js'\nimport './b/index.js'\nexport interface A extends Error {}\n", {
      'src/a/index.ts': "import './aug.js'\nexport {}\n",
      'src/b/index.ts': "import './aug.js'\nexport {}\n",
      'src/a/aug.ts': 'declare global {\n  interface Error { extra: number }\n}\nexport {}\n',
    }),
    after: pkg("import './a/index.js'\nimport './b/index.js'\nexport interface A extends Error {}\n", {
      'src/a/index.ts': "import './aug.js'\nexport {}\n",
      'src/b/index.ts': "import './aug.js'\nexport {}\n",
    }),
    lent,
    changes: {'.:A:instance:extra': 'unknown'},
  },
  {
    id: 'augmenting-declarations-removed-javascript-kept',
    title: "An augmenting package's declarations go, its JavaScript stays: they're missing, not there",
    before: pkg("import 'aug'\nexport interface A extends Error {}\n", {
      'node_modules/aug/package.json': JSON.stringify({name: 'aug', version: '1.0.0', main: 'index.js', types: 'index.d.ts'}),
      'node_modules/aug/index.js': 'export {}\n',
      'node_modules/aug/index.d.ts': 'declare global {\n  interface Error { extra: number }\n}\nexport {}\n',
    }),
    after: pkg("import 'aug'\nexport interface A extends Error {}\n", {
      'node_modules/aug/package.json': JSON.stringify({name: 'aug', version: '1.0.0', main: 'index.js'}),
      'node_modules/aug/index.js': 'export {}\n',
    }),
    lent,
    changes: {'.:A:instance:extra': 'unknown'},
  },
  {
    id: 'export-equals-of-a-named-import-goes-missing',
    title: '`export = Lib` of a namespace imported by name from a dependency that stops being installed: nothing removed',
    before: pkg(
      "import {Lib} from 'dep'\nexport = Lib\n",
      dep('export declare namespace Lib {\n  const data: number\n  function f(x: string): void\n}\n'),
      'src/index.cts',
    ),
    after: pkg("import {Lib} from 'dep'\nexport = Lib\n", {}, 'src/index.cts'),
    inputs: entry('src/index.cts'),
    lent,
    changes: {'.:* from "dep"': 'unknown', '.:data': 'unknown', '.:f': 'unknown'},
  },
  {
    id: 'return-of-an-alias-of-void',
    title: 'Everything installed, a function returning an alias of `void` returns `number`: not a break of a returned value',
    before: pkg('export type Id = void\nexport declare function f(): Id\n'),
    after: pkg('export type Id = void\nexport declare function f(): number\n'),
    lent,
    changes: {'.:f': 'unknown'},
  },
  {
    id: 'alias-through-a-local-barrel-changed',
    title: 'What a local barrel re-exports under the same name changes, its module missing: unknown',
    before: pkg("import type {Local} from './barrel.js'\nexport declare function f(x: Local): void\n", {
      'src/barrel.ts': "export type {X as Local} from 'dep'\n",
    }),
    after: pkg("import type {Local} from './barrel.js'\nexport declare function f(x: Local): void\n", {
      'src/barrel.ts': "export type {Y as Local} from 'dep'\n",
    }),
    lent,
    changes: {'.:f': 'unknown'},
  },
  missing(
    'members-and-overloads-read-from-a-changed-import',
    'A constructor, a later overload and a computed key read from an import that changes what it asks for: unknown',
    "import type {X as Local} from 'dep'\nimport {a as key} from 'dep'\nexport class C { constructor(x: Local) {} }\nexport declare function f(x: boolean): void\nexport declare function f(x: Local): void\nexport interface A { [key]: string }\n",
    "import type {Y as Local} from 'dep'\nimport {b as key} from 'dep'\nexport class C { constructor(x: Local) {} }\nexport declare function f(x: boolean): void\nexport declare function f(x: Local): void\nexport interface A { [key]: string }\n",
    {'.:A:instance:[ key ]': 'unknown', '.:C:constructor': 'unknown', '.:f': 'unknown'},
  ),
  missing(
    'spaces-inside-a-literal',
    'An inferred call changes only the spaces inside a string literal, its module missing: unknown, not unchanged',
    "import {load} from 'dep'\nexport const n = load('a b')\n",
    "import {load} from 'dep'\nexport const n = load('a  b')\n",
    {'.:n': 'unknown'},
  ),
  {
    id: 'resolved-format-target-after-an-unresolved-one',
    title: "The `import` target isn't generated and the `require` target declares the class: a change to it is seen",
    before: {
      'package.json': JSON.stringify({
        name: '@fixture/dual',
        type: 'module',
        exports: {'.': {import: './src/index.ts', require: './src/index.cts'}},
      }),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export {C} from './generated.js'\n",
      'src/index.cts': 'export class C { x!: string }\n',
    },
    after: {
      'package.json': JSON.stringify({
        name: '@fixture/dual',
        type: 'module',
        exports: {'.': {import: './src/index.ts', require: './src/index.cts'}},
      }),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export {C} from './generated.js'\n",
      'src/index.cts': 'export class C { x!: number }\n',
    },
    inputs: {},
    lent,
    changes: {'.:C:instance:x': 'breaking'},
  },
  {
    id: 'star-reached-at-runtime-and-as-a-type',
    title: 'A missing module reached through a barrel at runtime and as a type loses the runtime way: unknown',
    before: pkg("export type * from './barrel.js'\nexport * from './barrel.js'\n", {'src/barrel.ts': "export * from 'dep'\n"}),
    after: pkg("export type * from './barrel.js'\n", {'src/barrel.ts': "export * from 'dep'\n"}),
    lent,
    changes: {'.:* from "dep"': 'unknown'},
  },
  {
    id: 'namespace-import-of-an-augmented-module',
    title:
      "A value typed by a namespace import (`typeof web`), whose module an augmenting package stops adding to: unknown, and an own module's isn't",
    before: pkg(
      "import 'aug'\nimport * as local from './local.js'\nimport * as web from 'web'\nexport declare const l: typeof local\nexport declare const w: typeof web\n",
      {
        'src/local.ts': 'export const a = 1\n',
        ...installed('web', 'export declare function run(): void\n'),
        ...installed('aug', "import 'web'\ndeclare module 'web' {\n  function extra(): void\n}\nexport {}\n"),
      },
    ),
    after: pkg(
      "import 'aug'\nimport * as local from './local.js'\nimport * as web from 'web'\nexport declare const l: typeof local\nexport declare const w: typeof web\n",
      {
        'src/local.ts': 'export const a = 1\n',
        ...installed('web', 'export declare function run(): void\n'),
      },
    ),
    lent,
    changes: {'.:w': 'unknown'},
  },
  missing(
    'star-becomes-a-named-re-export',
    'An `export *` of a missing module becomes a named re-export of it: neither removed nor added',
    "export * from 'dep'\n",
    "export {f} from 'dep'\n",
    {'.:* from "dep"': 'unknown', '.:f': 'unknown'},
  ),
]

/** A CommonJS package whose entry point is `src/index.cts`. */
const cjs = (index: string): Files => pkg(index, {}, 'src/index.cts')

/** A third group: generic aliases, dependencies' members, augmentations and stars that read alike. */
export const THIRD_HUNT_COMPARISONS: readonly Comparison[] = [
  missing(
    'generic-helper-computes-from-what-didnt-resolve',
    "A generic alias computes from its argument (`Result<Request>`), whose member names a type that didn't resolve: unknown",
    "import type {Id} from 'dep'\ninterface Request { id: Id }\ntype Result<T extends {id: unknown}> = T['id'] extends string ? 1 : 2\ntype T = Result<Request>\nexport declare function f(x: T): void\ntype U = Result<Request> extends 1 ? 1 : 2 | 3\nexport declare function g(): U\n",
    "import type {Id} from 'dep'\ninterface Request { id: Id }\ntype Result<T extends {id: unknown}> = T['id'] extends string ? 2 : 1 | 3\ntype T = Result<Request>\nexport declare function f(x: T): void\ntype U = Result<Request> extends 1 ? 2 : 2\nexport declare function g(): U\n",
    {'.:f': 'unknown', '.:g': 'unknown'},
  ),
  {
    id: 'dependency-member-names-what-didnt-resolve',
    title:
      'An installed dependency\'s interface names a type from one that isn\'t (`Request["id"]`), indexed by a conditional that changes: unknown',
    before: pkg(
      "import type {Request} from 'web'\ntype T = Request['id'] extends string ? 1 : 2\nexport declare function f(x: T): void\n",
      installed('web', "import {Id} from 'dep'\nexport interface Request { id: Id }\n"),
    ),
    after: pkg(
      "import type {Request} from 'web'\ntype T = Request['id'] extends string ? 2 : 1 | 3\nexport declare function f(x: T): void\n",
      installed('web', "import {Id} from 'dep'\nexport interface Request { id: Id }\n"),
    ),
    lent,
    changes: {'.:f': 'unknown'},
  },
  {
    id: 'computed-over-an-augmented-global',
    title:
      'An augmenting package missing on both sides: a type computed from `keyof Error` changes, and a member it may declare is removed: unknown',
    before: pkg(
      "import 'aug'\ntype T = 'extra' extends keyof Error ? 1 : 2\nexport declare function f(x: T): void\nexport interface Options extends Error { extra: number }\n",
    ),
    after: pkg(
      "import 'aug'\ntype T = 'extra' extends keyof Error ? 2 : 2 | 3\nexport declare function f(x: T): void\nexport interface Options extends Error {}\n",
    ),
    lent,
    changes: {'.:Options:instance:extra': 'unknown', '.:f': 'unknown'},
  },
  lost(
    'computed-callable-goes-missing',
    "A variable typed by a conditional over a dependency's type that goes missing: no parameter is taken for removed or required",
    "import type {Id} from 'dep'\nexport declare const api: Id extends string ? () => void : (input: string) => void\n",
    'export type Id = string\n',
    {'.:api': 'unknown'},
  ),
  {
    id: 'own-function-augmented-by-a-generated-module',
    title: "A generated module that adds an overload to the package's own function isn't generated: no overload is lost",
    before: pkg("import './generated.js'\nexport declare function f(x: string): void\n", {
      'src/generated.ts': "import './index.js'\ndeclare module './index.js' {\n  function f(x: number): void\n}\n",
    }),
    after: pkg("import './generated.js'\nexport declare function f(x: string): void\n"),
    lent,
    changes: {'.:f': 'unknown'},
  },
  missing(
    'inherited-signatures-inferred-from-what-is-missing',
    "An inherited constructor's default, and a base's call, construct and index signatures, infer from another overload of what's missing: unknown",
    "import {get} from 'dep'\nclass Base { constructor(a = get(1)) {} }\nexport class Child extends Base {}\nconst c = get(1)\ninterface Callable { (x: typeof c): void; new (x: typeof c): object; [key: string]: typeof c }\nexport interface Both extends Callable {}\n",
    "import {get} from 'dep'\nclass Base { constructor(a = get(2)) {} }\nexport class Child extends Base {}\nconst c = get(2)\ninterface Callable { (x: typeof c): void; new (x: typeof c): object; [key: string]: typeof c }\nexport interface Both extends Callable {}\n",
    {'.:Both:call': 'unknown', '.:Both:construct': 'unknown', '.:Both:index:string': 'unknown', '.:Child:constructor': 'unknown'},
  ),
  missing(
    'shorthand-property-value-changes',
    "An object's shorthand property (`{k}`) is given another value an inferred call reads, its module missing: unknown",
    "import {get} from 'dep'\nconst k = 1 as const\nconst opts = { k }\nexport const v = get(opts.k)\n",
    "import {get} from 'dep'\nconst k = 2 as const\nconst opts = { k }\nexport const v = get(opts.k)\n",
    {'.:v': 'unknown'},
  ),
  {
    id: 'export-equals-forwards-another-namespace',
    title: '`export =` forwards another namespace of a dependency missing on both sides (`D.Legacy` to `D.Next`): unknown',
    before: cjs("import D = require('dep')\nexport = D.Legacy\n"),
    after: cjs("import D = require('dep')\nexport = D.Next\n"),
    inputs: entry('src/index.cts'),
    lent,
    changes: {'.:* from "dep"': 'unknown'},
  },
  {
    id: 'export-equals-of-another-named-import',
    title: '`export = Lib` of another name imported as `Lib` from a dependency missing on both sides: unknown',
    before: cjs("import {Legacy as Lib} from 'dep'\nexport = Lib\n"),
    after: cjs("import {Next as Lib} from 'dep'\nexport = Lib\n"),
    inputs: entry('src/index.cts'),
    lent,
    changes: {'.:* from "dep"': 'unknown'},
  },
  {
    id: 'named-re-export-through-a-changed-star-barrel',
    title: 'A name re-exported from a local barrel whose `export *` now names another missing module: unknown',
    before: pkg("export {run} from './barrel.js'\nimport {go} from './barrel.js'\nexport {go}\n", {
      'src/barrel.ts': "export * from 'legacy'\n",
    }),
    after: pkg("export {run} from './barrel.js'\nimport {go} from './barrel.js'\nexport {go}\n", {
      'src/barrel.ts': "export * from 'next'\n",
    }),
    lent,
    changes: {'.:go': 'unknown', '.:run': 'unknown'},
  },
  {
    id: 'same-star-spelling-in-another-directory',
    title: "An `export *` of a module that isn't generated, spelled the same in another directory: unknown, not unchanged",
    before: pkg("export * from './legacy/index.js'\n", {'src/legacy/index.ts': "export * from './generated.js'\n"}),
    after: pkg("export * from './next/index.js'\n", {'src/next/index.ts': "export * from './generated.js'\n"}),
    lent,
    changes: {'.:* from "./generated.js"': 'unknown'},
  },
]

/** `web`, installed, whose `Request` and `get` a plugin that isn't installed augments. */
const web = installed('web', 'export interface Request { url: string }\nexport declare function get(key: string): string\n')

/** A package that registers `plugin` (imported for its `install`, not installed) beside `web`, with this source after it. */
const registering = (source: string): Files =>
  pkg(`import {install} from 'plugin'\ninstall()\nimport {get, type Request} from 'web'\n${source}`, web)

/** A package whose `@api` (by `paths`) or `#api` (by its manifest's `imports`) is a module that isn't generated, at `target`. */
const remapped = (index: string, target: string, hash = false): Files => ({
  'package.json': JSON.stringify({name: '@fixture/hunt', type: 'module', ...(hash ? {imports: {'#api': target}} : {})}),
  'tsconfig.json': tsconfig(hash ? {} : {paths: {'@api': [target]}}),
  'src/index.ts': index,
})

/** A fourth group: overload choice, plugins that augment, barrels and configured remaps. */
export const FOURTH_HUNT_COMPARISONS: readonly Comparison[] = [
  missing(
    'inferred-return-through-an-overload-chosen-by-what-is-missing',
    "An inferred return passes what didn't resolve to an overloaded function, and the source changes: unknown, not compatible or unchanged",
    "import {get} from 'dep'\ndeclare function normalize(value: string): string\ndeclare function normalize(value: number): number\nexport function read() { return normalize(get('id')) }\nexport const arrow = () => normalize(get('id'))\nexport class C { get value() { return normalize(get('id')) } }\n",
    "import {get} from 'dep'\ndeclare function normalize(value: string): string\ndeclare function normalize(value: number): number\nexport function read() { return 'ok' as const }\nexport const arrow = () => normalize(get('name'))\nexport class C { get value() { return normalize(get('name')) } }\n",
    {'.:C:instance:value': 'unknown', '.:arrow': 'unknown', '.:read': 'unknown'},
  ),
  {
    id: 'plugin-imported-for-its-names-augments-another-package',
    title:
      'A plugin imported for its `install`, not installed on either side, augments `web`: what infers from `web`, and a member `Request` may declare, are unknown',
    before: registering(
      "const value = get('user')\nexport declare function f(): typeof value\nexport const g = get('user')\nexport interface AppRequest extends Request { user: string }\n",
    ),
    after: registering(
      "const value = 'ok'\nexport declare function f(): typeof value\nexport const g = get('url')\nexport interface AppRequest extends Request {}\n",
    ),
    lent,
    changes: {'.:AppRequest:instance:user': 'unknown', '.:f': 'unknown', '.:g': 'unknown'},
  },
  {
    id: 'computed-over-an-alias-of-an-augmented-global',
    title:
      'An augmenting package missing on both sides: a type computed through an alias of `Error`, or a generic helper, changes: unknown',
    before: pkg(
      "import 'aug'\ntype E = Error\ntype T = 'extra' extends keyof E ? 1 : 2\nexport declare function f(x: T): void\ntype Has<R> = 'extra' extends keyof R ? 1 : 2\nexport declare function g(x: Has<Error>): void\n",
    ),
    after: pkg(
      "import 'aug'\ntype E = Error\ntype T = 'extra' extends keyof E ? 2 : 2 | 3\nexport declare function f(x: T): void\ntype Has<R> = 'extra' extends keyof R ? 2 : 2 | 3\nexport declare function g(x: Has<Error>): void\n",
    ),
    lent,
    changes: {'.:f': 'unknown', '.:g': 'unknown'},
  },
  missing(
    'nested-indexed-access-through-interfaces',
    'A computation looks through two interfaces (`Box["user"]["id"]`), or a generic interface, to a type that didn\'t resolve: unknown',
    "import type {Id} from 'dep'\ninterface User { id: Id }\ninterface Box { user: User }\ntype Val = Box['user']['id'] extends string ? 1 : 2\nexport declare function f(x: Val): void\ninterface Result<T extends {id: unknown}> { value: T['id'] extends string ? 1 : 2 }\ntype Res = Result<User>\nexport declare function g(x: Res['value']): void\n",
    "import type {Id} from 'dep'\ninterface User { id: Id }\ninterface Box { user: User }\ntype Val = Box['user']['id'] extends string ? 2 : 1 | 3\nexport declare function f(x: Val): void\ninterface Result<T extends {id: unknown}> { value: T['id'] extends string ? 2 : 1 | 3 }\ntype Res = Result<User>\nexport declare function g(x: Res['value']): void\n",
    {'.:f': 'unknown', '.:g': 'unknown'},
  ),
  {
    id: 'named-barrel-before-a-changed-star-barrel',
    title: 'A name re-exported through a named barrel, then a star barrel that now names another missing module: unknown',
    before: pkg("export {run} from './api.js'\n", {
      'src/api.ts': "export {run} from './barrel.js'\n",
      'src/barrel.ts': "export * from 'old'\n",
    }),
    after: pkg("export {run} from './api.js'\n", {
      'src/api.ts': "export {run} from './barrel.js'\n",
      'src/barrel.ts': "export * from 'next'\n",
    }),
    lent,
    changes: {'.:run': 'unknown'},
  },
  {
    id: 'declarations-reading-through-a-changed-star-barrel',
    title: 'A default export, a constant and a type read a name through a star barrel that now names another missing module: unknown',
    before: pkg(
      "import {run} from './barrel.js'\nexport default run\nexport const fn = run\nexport type Result = Parameters<typeof run>[0]\n",
      {'src/barrel.ts': "export * from 'old'\n"},
    ),
    after: pkg(
      "import {run} from './barrel.js'\nexport default run\nexport const fn = run\nexport type Result = Parameters<typeof run>[0]\n",
      {'src/barrel.ts': "export * from 'next'\n"},
    ),
    lent,
    changes: {'.:Result': 'unknown', '.:default': 'unknown', '.:fn': 'unknown'},
  },
  {
    id: 'parallel-barrels-with-the-same-star-spelling',
    title: 'Two barrels each `export * from "./generated.js"`, neither generated, and one goes: unknown, not unchanged',
    before: pkg("export * from './a/index.js'\nexport * from './b/index.js'\n", {
      'src/a/index.ts': "export * from './generated.js'\n",
      'src/b/index.ts': "export * from './generated.js'\n",
    }),
    after: pkg("export * from './a/index.js'\n", {
      'src/a/index.ts': "export * from './generated.js'\n",
      'src/b/index.ts': "export * from './generated.js'\n",
    }),
    lent,
    changes: {'.:* from "./generated.js"': 'unknown'},
  },
  {
    id: 'missing-module-remapped-by-paths',
    title: "`paths` sends `@api` to another module that isn't generated: unknown, not unchanged",
    before: remapped("export {run} from '@api'\nimport {go} from '@api'\nexport const fn = go\n", './src/old.ts'),
    after: remapped("export {run} from '@api'\nimport {go} from '@api'\nexport const fn = go\n", './src/next.ts'),
    lent,
    changes: {'.:fn': 'unknown', '.:run': 'unknown'},
  },
  {
    id: 'missing-module-remapped-by-imports',
    title: "The manifest's `imports` sends `#api` to another module that isn't generated: unknown, not unchanged",
    before: remapped("export {run} from '#api'\n", './src/old.ts', true),
    after: remapped("export {run} from '#api'\n", './src/next.ts', true),
    lent,
    changes: {'.:run': 'unknown'},
  },
]

/** A plugin, not installed, that adds an overload to `web`'s `get` and an export to `web`, and exports `install`. */
const plugin = installed(
  'plugin',
  "import 'web'\ndeclare module 'web' {\n  function get(key: 'user'): number\n  function extra(x: string): void\n}\nexport declare function install(): void\n",
)

/** A package with this `tsconfig.json` `paths` or manifest `imports`, whose targets aren't generated. */
const configured = (index: string, options: {paths?: Record<string, string[]>; imports?: Record<string, unknown>}): Files => ({
  'package.json': JSON.stringify({name: '@fixture/hunt', type: 'module', ...(options.imports ? {imports: options.imports} : {})}),
  'tsconfig.json': tsconfig(options.paths ? {paths: options.paths} : {}),
  'src/index.ts': index,
})

/** A fifth group: re-exported plugins, factories, fallback targets and forwarding modules. */
export const FIFTH_HUNT_COMPARISONS: readonly Comparison[] = [
  {
    id: 'plugin-re-exported-by-an-installed-bridge',
    title:
      "An installed package re-exports `install` from a plugin that isn't installed, which augments `web`: what infers from `web` is unknown",
    before: pkg(
      "import {install} from 'bridge'\nimport {get} from 'web'\ninstall()\nexport {install}\nconst value = get('user')\nexport declare function f(): typeof value\n",
      {
        ...web,
        ...installed('bridge', "export {install} from 'plugin'\n"),
      },
    ),
    after: pkg(
      "import {install} from 'bridge'\nimport {get} from 'web'\ninstall()\nexport {install}\nconst value = 'ok'\nexport declare function f(): typeof value\n",
      {
        ...web,
        ...installed('bridge', "export {install} from 'plugin'\n"),
      },
    ),
    lent,
    changes: {'.:f': 'unknown'},
  },
  missing(
    'overloaded-factory-chosen-by-what-is-missing',
    "A function an overloaded factory returns, picked by an argument that didn't resolve: no parameter is taken for required",
    "import {get} from 'dep'\ndeclare function make(x: string): () => void\ndeclare function make(x: number): (n: number) => void\nexport const fn = make(get('id'))\n",
    "import {get} from 'dep'\ndeclare function make(x: string): () => void\ndeclare function make(x: number): (n: number) => void\nexport const fn = make(123)\n",
    {'.:fn': 'unknown'},
  ),
  {
    id: 'missing-module-remapped-behind-a-fallback',
    title: '`paths` gives a fallback first, and the target after it changes; neither is generated: unknown',
    before: configured("export {run} from '@api/client'\n", {
      paths: {'@api/*': ['./src/broad/*.ts'], '@api/client': ['./src/optional.ts', './src/old.ts']},
    }),
    after: configured("export {run} from '@api/client'\n", {
      paths: {'@api/*': ['./src/broad/*.ts'], '@api/client': ['./src/optional.ts', './src/next.ts']},
    }),
    lent,
    changes: {'.:run': 'unknown'},
  },
  {
    id: 'missing-module-remapped-under-a-condition',
    title: "The manifest's `imports` changes `#client`'s `import` target, its `require` target first; neither is generated: unknown",
    before: configured("export {run} from '#client'\n", {imports: {'#client': {require: './src/fallback.cts', import: './src/old.ts'}}}),
    after: configured("export {run} from '#client'\n", {imports: {'#client': {require: './src/fallback.cts', import: './src/next.ts'}}}),
    lent,
    changes: {'.:run': 'unknown'},
  },
  {
    id: 'augmentation-adds-an-export-behind-a-star',
    title: 'The plugin that adds `extra` to `web`, which the package re-exports with `export *`, stops being installed: not removed',
    before: pkg("import {install} from 'plugin'\ninstall()\nexport * from 'web'\n", {...web, ...plugin}),
    after: pkg("import {install} from 'plugin'\ninstall()\nexport * from 'web'\n", web),
    lent,
    changes: {'.:extra': 'unknown', '.:get': 'unknown'},
  },
  {
    id: 'export-equals-through-a-forwarding-module-goes-missing',
    title: '`export =` of a module of its own that forwards a dependency with `export =`, the dependency going missing: nothing removed',
    before: pkg(
      "import D = require('./bridge.cjs')\nexport = D\n",
      {'src/bridge.cts': "import D = require('dep')\nexport = D\n", ...dep('export declare function run(x: string): void\n')},
      'src/index.cts',
    ),
    after: pkg(
      "import D = require('./bridge.cjs')\nexport = D\n",
      {'src/bridge.cts': "import D = require('dep')\nexport = D\n"},
      'src/index.cts',
    ),
    inputs: entry('src/index.cts'),
    lent,
    changes: {'.:* from "dep"': 'unknown', '.:run': 'unknown'},
  },
]

/** Cases found in code review: precedence of targets, spaced keys, undeclared names and format targets. */
export const REVIEW_HUNT_COMPARISONS: readonly Comparison[] = [
  {
    id: 'exact-imports-key-beside-a-wildcard',
    title: "The manifest's exact `#client` changes, a `#*` wildcard beside it; neither target is generated: unknown",
    before: configured("export {run} from '#client'\n", {imports: {'#*': './src/fallback/*.ts', '#client': './src/old.ts'}}),
    after: configured("export {run} from '#client'\n", {imports: {'#*': './src/fallback/*.ts', '#client': './src/next.ts'}}),
    lent,
    changes: {'.:run': 'unknown'},
  },
  {
    id: 'missing-module-remapped-by-base-url',
    title: '`baseUrl` moves where `paths` sends `@api`, neither target generated: unknown',
    before: {
      ...configured("export {run} from '@api'\n", {}),
      'tsconfig.json': tsconfig({baseUrl: './src/old', paths: {'@api': ['./api.ts']}}),
    },
    after: {
      ...configured("export {run} from '@api'\n", {}),
      'tsconfig.json': tsconfig({baseUrl: './src/next', paths: {'@api': ['./api.ts']}}),
    },
    lent,
    changes: {'.:run': 'unknown'},
  },
  missing(
    'spaced-key-from-a-changed-import',
    'A member keyed `[ key ]`, spaces and all, by an import that now asks for another name, its module missing: unknown',
    "import {a as key} from 'dep'\nexport interface A { [ key ]: string }\n",
    "import {b as key} from 'dep'\nexport interface A { [ key ]: string }\n",
    {'.:A:instance:[ key ]': 'unknown'},
  ),
  {
    id: 'undeclared-name-in-an-inferred-return',
    title: 'An inferred return passes a name nothing declares to an overloaded function, and nothing else is unresolved: unknown',
    before: pkg(
      'declare function normalize(value: string): string\ndeclare function normalize(value: number): number\nexport function read() { return normalize(missing) }\n',
    ),
    after: pkg(
      "declare function normalize(value: string): string\ndeclare function normalize(value: number): number\nexport function read() { return 'ok' as const }\n",
    ),
    lent,
    changes: {'.:read': 'unknown'},
  },
  {
    id: 'star-from-two-format-targets',
    title: 'The `require` target forwards another namespace of a missing module the `import` target star-exports: unknown',
    before: {
      'package.json': JSON.stringify({
        name: '@fixture/dual',
        type: 'module',
        exports: {'.': {import: './src/index.ts', require: './src/index.cts'}},
      }),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export * from 'dep'\n",
      'src/index.cts': "import D = require('dep')\nexport = D.Legacy\n",
    },
    after: {
      'package.json': JSON.stringify({
        name: '@fixture/dual',
        type: 'module',
        exports: {'.': {import: './src/index.ts', require: './src/index.cts'}},
      }),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export * from 'dep'\n",
      'src/index.cts': "import D = require('dep')\nexport = D.Next\n",
    },
    inputs: {},
    lent,
    changes: {'.:* from "dep"': 'unknown'},
  },
]
