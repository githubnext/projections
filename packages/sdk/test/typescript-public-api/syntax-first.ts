// Synthetic packages, one for each way a whole typescript-public-api extraction has failed on real repositories'
// revisions (docs/design/typescript-public-api-syntax-first.md#fixtures), written by hand, never copied from one. Each
// says what the checked analysis and the syntax-first one should do with it. The measurement script
// (tools/scripts/typescript-public-api-syntax-first.mjs) runs them too.

import type {Json} from '@githubnext/projections-sdk/extractors/typescript-public-api'

/** A package's files by their path from its root, a manifest and tsconfig included. */
export type Files = Record<string, string>

/** What an analysis should do with a fixture: extract it, or fail. */
export type Outcome = 'extracts' | 'fails'

export interface Fixture {
  /** Its name, in kebab case. */
  readonly id: string
  /** The class of failure it reproduces, in a few words. */
  readonly title: string
  /** Its files. */
  readonly files: Files
  /** The definition's inputs; by default, the entry point `src/index.ts` as `.`. */
  readonly inputs?: Record<string, Json>
  /** What the checked analysis does with it. */
  readonly checked: Outcome
  /** What the syntax-first analysis does with it. */
  readonly syntaxFirst: Outcome
  /**
   * The entities syntax first marks as using a type that didn't resolve, by their ID after the package and subpath
   * (`Options:instance:app` for a member), each with the names it marks.
   */
  readonly marked?: Readonly<Record<string, readonly string[]>>
  /**
   * What the extraction records missing (`metadata.missingAmbient`), in either analysis that extracts it, and what each
   * entity records it reaches that those could add to (`contract.native.ambient`), by its ID after the package and
   * subpath: nothing, unless given.
   */
  readonly missingAmbient?: readonly string[]
  readonly ambient?: Readonly<Record<string, readonly string[]>>
  /** Entities, by their ID after the package and subpath, whose syntax-first signature is exactly checked's. */
  readonly sameAsChecked?: readonly string[]
  /**
   * Every entity syntax first draws, by subpath, each by its ID after the package and subpath: the declarations that
   * use what didn't resolve and the healthy ones beside them, so an extraction that loses or invents one fails. Required
   * of every fixture syntax first extracts.
   */
  readonly ids?: Readonly<Record<string, readonly string[]>>
  /** Syntax-first signatures, by the entity's ID after the package and subpath. */
  readonly signatures?: Readonly<Record<string, string>>
  /**
   * Files of the checkout the runner lends the revision its installed `node_modules` from, where the revision has
   * none: read from the checkout, though the compiler names them under the revision.
   */
  readonly lent?: Files
}

export const manifest = (name: string): string => JSON.stringify({name, type: 'module'})
export const strict = {strict: true, module: 'nodenext', moduleResolution: 'nodenext', target: 'es2022', noEmit: true}
export const tsconfig = (compilerOptions: Record<string, unknown> = {}, rest: Record<string, unknown> = {}): string =>
  JSON.stringify({compilerOptions: {...strict, skipLibCheck: true, ...compilerOptions}, include: ['src'], ...rest})
/** An installed package of declarations alone. */
export const installed = (name: string, declarations: string): Files => ({
  [`node_modules/${name}/package.json`]: JSON.stringify({name, version: '1.0.0', types: 'index.d.ts'}),
  [`node_modules/${name}/index.d.ts`]: declarations,
})

/** How many unexported types the nested-types fixture declares, each naming several of the next few. */
export const NESTED_TYPES = 40

/**
 * Unexported types that nest deeply and name each other many times, as a large application's do: expanding each
 * whenever it's named grows exponentially with their depth.
 */
function nestedTypes(count: number): string {
  const lines: string[] = []
  for (let index = 0; index < count; index++) {
    const next = (step: number): number => Math.min(index + step, count - 1)
    lines.push(
      `interface T${index} {`,
      `  p0: T${next(1)}`,
      `  p1: T${next(2)}[]`,
      `  p2: T${next(3)}`,
      `  p3: T${next(1)}[]`,
      `  q0: { a: string; b: number | null; c?: (x: T${next(1)}) => void }`,
      `  q1: { a: string; b: number | null; c?: (x: T${next(2)}) => void }`,
      '}',
      `type U${index} = { kind: 'u${index}'; value: T${index} } | { kind: 'v${index}'; other: U${next(1)} }`,
    )
  }
  for (let index = 0; index < count; index += 4) {
    lines.push(`export interface E${index} { a: T${index}; b: U${index}; c(x: T${index}): U${index} }`)
    lines.push(`export function f${index}(x: T${index}, y: U${index}): T${index} { return x }`)
  }
  return `${lines.join('\n')}\n`
}

/** The entities the nested-types fixture draws: each fourth type's exported interface, with its members, and function. */
function nestedIds(count: number): string[] {
  const ids: string[] = []
  for (let index = 0; index < count; index += 4) {
    ids.push(`E${index}`, `E${index}:instance:a`, `E${index}:instance:b`, `E${index}:instance:c`, `f${index}`)
  }
  return ids
}

/** How many kinds of element, and of helper, the recursive-types fixture declares, each naming the union of all elements. */
export const RECURSIVE_KINDS = 8
export const RECURSIVE_HELPERS = 3
/** How many exported functions the recursive-types fixture declares, each using the union. */
export const RECURSIVE_OPS = 40

/**
 * Unexported element and helper types that all name each other through one union, as a drawing application's scene
 * graph does: nearly every expansion meets a type already being expanded around it, so its text depends on what's
 * around it.
 */
function recursiveTypes(kinds: number, helpers: number): string {
  const lines: string[] = []
  const elements: string[] = []
  for (let index = 0; index < helpers; index++) {
    lines.push(
      `type Helper${index} = { owner: Element; next: Helper${(index + 1) % helpers} | null; items: ReadonlyArray<Element>; map: ReadonlyMap<string, Element> }`,
    )
  }
  for (let index = 0; index < kinds; index++) {
    const fields = Array.from({length: helpers}, (_, helper) => `h${helper}: Helper${helper} | null`).join('; ')
    lines.push(`type Kind${index}Element = { type: 'kind${index}'; id: string; parent: Element | null; ${fields} }`)
    elements.push(`Kind${index}Element`)
  }
  lines.push(`type Element = ${elements.join(' | ')}`)
  for (let index = 0; index < RECURSIVE_OPS; index++) {
    lines.push(`export function op${index}(element: Element, helper: Helper${index % helpers}): Element | null { return null }`)
  }
  return `${lines.join('\n')}\n`
}

/** How many test files the whole-program fixture's tsconfig includes beside its small API. */
export const TEST_FILES = 400

/** A test file with an implementation the checker has to check, which the API never imports. */
const testFile = (index: number): string => `import {total} from '../src/index.js'
export function check${index}(values: readonly number[]): Map<string, number[]> {
  const groups = new Map<string, number[]>()
  for (const value of values) {
    const key = value % 2 === 0 ? 'even' : 'odd'
    groups.set(key, [...(groups.get(key) ?? []), total([value, ${index}])])
  }
  return groups
}
`

export const FIXTURES: readonly Fixture[] = [
  {
    id: 'missing-dependency',
    title: "A dependency the API's types name isn't installed",
    files: {
      'package.json': manifest('@fixture/server'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `import {Hono, type MiddlewareHandler} from 'hono'
export interface ServeOptions {
  app: Hono
  middleware?: MiddlewareHandler[]
  port: number
}
export function serve(options: ServeOptions): void {}
export class Server extends Hono {}
export const VERSION = '1.0.0'
`,
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("hono")'],
    ids: {
      '.': [
        'ServeOptions',
        'ServeOptions:instance:app',
        'ServeOptions:instance:middleware',
        'ServeOptions:instance:port',
        'Server',
        'Server:constructor',
        'VERSION',
        'serve',
      ],
    },
    marked: {
      Server: ['Hono'],
      'ServeOptions:instance:app': ['Hono'],
      'ServeOptions:instance:middleware': ['MiddlewareHandler'],
    },
  },
  {
    id: 'ungenerated-client',
    title: "Generated sources (a database client) aren't generated at this revision",
    files: {
      'package.json': manifest('@fixture/data'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `import type {User} from './generated/client.js'
export {PrismaClient} from './generated/client.js'
export type {User} from './generated/client.js'
export function greet(user: User): string {
  return 'hello'
}
export function connect(url: string): Promise<void> {
  return Promise.resolve()
}
`,
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("./src/generated/client.js")'],
    // Missing a module of its own, what `connect` returns (`Promise`) may have been added to there, and so may the
    // package's own functions (an overload, by `declare module "./index.js"`).
    ambient: {connect: ['Promise', 'connect'], greet: ['greet']},
    ids: {
      '.': ['PrismaClient', 'User', 'connect', 'greet'],
    },
    marked: {
      PrismaClient: ['import("./generated/client.js").PrismaClient'],
      User: ['import("./generated/client.js").User'],
      greet: ['User'],
    },
  },
  {
    id: 'generated-tsconfig',
    title: 'The tsconfig extends one a tool generates (its `paths` aliases with it)',
    files: {
      'package.json': manifest('@fixture/app'),
      'tsconfig.json': JSON.stringify({extends: './.generated/tsconfig.json', compilerOptions: {...strict}, include: ['src']}),
      'src/index.ts': `import type {Session} from '$lib/session'
export function load(session: Session): string {
  return 'ok'
}
export interface PageData {
  title: string
}
`,
      'src/lib/session.ts': 'export interface Session {\n  user: string\n}\n',
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("$lib/session")'],
    ids: {
      '.': ['PageData', 'PageData:instance:title', 'load'],
    },
    marked: {load: ['Session']},
  },
  {
    id: 'dependency-declaration-errors',
    title: "A dependency's own declarations have type errors",
    files: {
      'package.json': manifest('@fixture/worker'),
      'tsconfig.json': tsconfig({skipLibCheck: false}),
      'src/index.ts': `import type {Env} from '@fixture/runtime'
export function handle(env: Env): Response {
  return new Response(env.name)
}
export const RUNTIME = 'worker'
`,
      ...installed(
        '@fixture/runtime',
        `export interface Env {
  name: string
}
export interface Binding extends Env {
  name: number
}
`,
      ),
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['RUNTIME', 'handle'],
    },
  },
  {
    id: 'ignored-optional-peer',
    title: "A dependency's declarations @ts-ignore an optional peer that isn't installed",
    files: {
      'package.json': manifest('@fixture/site'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `import type {BuildOptions} from '@fixture/bundler'
export interface SiteConfig extends BuildOptions {
  root: string
}
`,
      ...installed(
        '@fixture/bundler',
        `// @ts-ignore the peer is optional
import type {DevToolsConfig} from '@fixture/devtools'
export interface BuildOptions {
  devtools?: DevToolsConfig
  minify?: boolean
}
`,
      ),
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    // The dependency's import of its optional peer doesn't resolve, and the peer may add to what `SiteConfig` extends.
    missingAmbient: ['peer "@fixture/devtools"'],
    ambient: {SiteConfig: ['BuildOptions']},
    ids: {
      '.': ['SiteConfig', 'SiteConfig:instance:devtools', 'SiteConfig:instance:minify', 'SiteConfig:instance:root'],
    },
    marked: {'SiteConfig:instance:devtools': ['DevToolsConfig']},
  },
  {
    id: 'untyped-module',
    title: 'A type comes from an untyped JavaScript module, without `noImplicitAny`',
    files: {
      'package.json': manifest('@fixture/legacy'),
      'tsconfig.json': tsconfig({strict: false}),
      'src/index.ts': `import {Transport} from './transport.js'
export function connect(transport: Transport): void {}
export function close(): void {}
`,
      'src/transport.js': 'export class Transport {}\n',
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['close', 'connect'],
    },
    marked: {connect: ['Transport']},
  },
  {
    id: 'implicit-any-parameter',
    title: 'An exported function leaves a parameter untyped under `strict`',
    files: {
      'package.json': manifest('@fixture/adapter'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `export function toStatic(app, options?: {dir: string}): Promise<void> {
  return Promise.resolve()
}
export function version(): string {
  return '1.0.0'
}
`,
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['toStatic', 'version'],
    },
  },
  {
    id: 'type-error-in-implementation',
    title: 'A type error in an implementation, in a file that declares the API',
    files: {
      'package.json': manifest('@fixture/math'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `export function total(values: readonly number[]): number {
  const label: string = values.length
  return values.reduce((sum, value) => sum + value, 0)
}
export function mean(values: readonly number[]): number {
  return values.length
}
`,
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['mean', 'total'],
    },
  },
  {
    id: 'non-typescript-module',
    title: 'An entry point re-exports a module TypeScript has no declarations for (a `.vue` component)',
    files: {
      'package.json': manifest('@fixture/devtools'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `export {default as Devtools} from './Devtools.vue'
export function mount(selector: string): void {}
`,
      'src/Devtools.vue': '<template><div /></template>\n',
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("./src/Devtools.vue")'],
    // Missing a module of its own, which may add an overload to its own `mount`.
    ambient: {mount: ['mount']},
    ids: {
      '.': ['Devtools', 'mount'],
    },
    // Marked with what it asks the module for (`default`), not the name it's exported by.
    marked: {Devtools: ['import("./Devtools.vue").default']},
  },
  {
    id: 'whole-program',
    title: 'A tsconfig that includes far more than the API: its tests, which the whole-program check reads',
    files: {
      'package.json': JSON.stringify({name: '@fixture/stats', type: 'module', exports: {'.': './src/index.ts'}}),
      'tsconfig.json': JSON.stringify({compilerOptions: {...strict, skipLibCheck: true}, include: ['src', 'test']}),
      'src/index.ts': `export function total(values: readonly number[]): number {
  return values.reduce((sum, value) => sum + value, 0)
}
`,
      ...Object.fromEntries(Array.from({length: TEST_FILES}, (_, index) => [`test/check${index}.test.ts`, testFile(index)])),
    },
    inputs: {tsconfig: 'tsconfig.json'},
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['total'],
    },
  },
  {
    id: 'unbuilt-entry-point',
    title: "The entry point is build output that isn't committed (a boundary: both fail)",
    files: {
      'package.json': JSON.stringify({name: '@fixture/built', type: 'module', exports: {'.': {types: './dist/index.d.ts'}}}),
      'tsconfig.json': tsconfig(),
      'src/index.ts': 'export const value = 1\n',
    },
    inputs: {},
    checked: 'fails',
    syntaxFirst: 'fails',
  },
  {
    id: 'unparsed-entry-point',
    title: "The entry point doesn't parse (a boundary: both fail)",
    files: {
      'package.json': manifest('@fixture/broken'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': 'export function broken(: string {\n',
    },
    checked: 'fails',
    syntaxFirst: 'fails',
  },
  {
    id: 'mapped-members-and-own-aliases',
    title: "Written as declared: a mapped type's members, an alias of a generic alias, a function in a union, a pattern",
    files: {
      'package.json': manifest('@fixture/plugins'),
      'tsconfig.json': tsconfig(),
      'src/hooks.ts': `export interface FunctionHooks {
  renderError: (this: Context, error: Error) => void
  load: (id: string) => string | null
}
export interface Context { id: string }
type MakeAsync<F> = F extends (this: infer This, ...parameters: infer Arguments) => infer Return
  ? (this: This, ...parameters: Arguments) => Return | Promise<Return>
  : never
type ObjectHook<T, O = {}> = T | ({ handler: T; order?: 'pre' | 'post' } & O)
export type PluginHooks = { [K in keyof FunctionHooks]: ObjectHook<MakeAsync<FunctionHooks[K]>, { sequential?: boolean }> }
`,
      'src/index.ts': `import type {PluginHooks} from './hooks.js'
export type {Context} from './hooks.js'
export interface Plugin extends Partial<PluginHooks> { name: string }
type Thenable<T> = T | Promise<T>
export type PluginOption = Thenable<Plugin | { name: string } | false | PluginOption[]>
type Debugger = (formatter: unknown, ...args: unknown[]) => void
export interface RunnerOptions { debug?: Debugger | undefined; list?: (Debugger | null)[] }
export function onPosition(handler: ({position}: {position: number}) => void, {a,   b}: {a: string; b: number}): void {}
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': [
        'Context',
        'Context:instance:id',
        'Plugin',
        'Plugin:instance:load',
        'Plugin:instance:name',
        'Plugin:instance:renderError',
        'PluginOption',
        'RunnerOptions',
        'RunnerOptions:instance:debug',
        'RunnerOptions:instance:list',
        'onPosition',
      ],
    },
    sameAsChecked: [
      'Plugin:instance:renderError',
      'Plugin:instance:load',
      'PluginOption',
      'RunnerOptions:instance:debug',
      'RunnerOptions:instance:list',
      'onPosition',
    ],
  },
  {
    id: 'import-alias-beside-a-type-parameter',
    title: 'An import renamed beside a type parameter with its original name',
    files: {
      'package.json': manifest('@fixture/routes'),
      'tsconfig.json': tsconfig(),
      'src/shape.ts': "export type RouteId = 'home' | 'about'\n",
      'src/index.ts': `import type {RouteId as AppRouteId} from './shape.js'
export type {RouteId} from './shape.js'
export interface Load<RouteId extends AppRouteId | null = AppRouteId | null> { route: RouteId }
export function go(route: AppRouteId): void {}
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['Load', 'Load:instance:route', 'RouteId', 'go'],
    },
    signatures: {
      Load: 'interface Load<RouteId extends import("./shape.js").RouteId | null = import("./shape.js").RouteId | null>',
      go: 'go(route: RouteId): void',
    },
  },
  {
    id: 'local-names-where-the-canonical-one-is-shadowed',
    title: "A shadowed name written by its module, not by a local name readers can't write",
    files: {
      'package.json': manifest('@fixture/sockets'),
      'tsconfig.json': tsconfig(),
      ...installed('@fixture/core', 'export interface SomeType { kind: string }\nexport interface MinifyOptions { mangle: boolean }\n'),
      'src/ws.ts': 'export declare class WebSocket { readonly protocol: string }\n',
      'src/index.ts': `import type {WebSocket as WebSocketTypes} from './ws.js'
import type {MinifyOptions as MinifyOptions$1} from '@fixture/core'
import * as core from '@fixture/core'
export type {WebSocket as WebSocketAlias} from './ws.js'
export interface Client { socket: WebSocketTypes }
export class WebSocket { client?: Client }
export interface MinifyOptions extends MinifyOptions$1 { compress: boolean }
export type SomeType = core.SomeType | string
export function narrow<B extends core.SomeType>(value: B): B { return value }
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': [
        'Client',
        'Client:instance:socket',
        'MinifyOptions',
        'MinifyOptions:instance:compress',
        'MinifyOptions:instance:mangle',
        'SomeType',
        'WebSocket',
        'WebSocket:constructor',
        'WebSocket:instance:client',
        'WebSocketAlias',
        'WebSocketAlias:instance:protocol',
        'narrow',
      ],
    },
    signatures: {
      'Client:instance:socket': 'socket: WebSocketAlias',
      MinifyOptions: 'interface MinifyOptions extends import("@fixture/core").MinifyOptions',
      narrow: 'narrow<B extends import("@fixture/core").SomeType>(value: B): B',
    },
  },
  {
    id: 'shadowed-name-from-a-relative-module',
    title: "A shadowed name from a relative module: by the API's name for it, else by the module as the source writes it",
    files: {
      'package.json': manifest('@fixture/relay'),
      'tsconfig.json': tsconfig(),
      // Declarations, whose types are spelled by name though the API doesn't export them.
      'src/local.d.ts': 'export declare class Socket { readonly local: true }\nexport declare class Channel { readonly local: true }\n',
      'src/index.ts': `import type {Socket as SocketAlias, Channel as ChannelAlias} from './local.js'
export type {Socket as SocketExport} from './local.js'
export interface Client { socket: SocketAlias; channel: ChannelAlias }
export declare class Socket { readonly protocol: string }
export declare class Channel { readonly name: string }
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': [
        'Channel',
        'Channel:constructor',
        'Channel:instance:name',
        'Client',
        'Client:instance:channel',
        'Client:instance:socket',
        'Socket',
        'Socket:constructor',
        'Socket:instance:protocol',
        'SocketExport',
        'SocketExport:instance:local',
      ],
    },
    signatures: {
      'Client:instance:socket': 'socket: SocketExport',
      'Client:instance:channel': 'channel: import("./local.js").Channel',
    },
  },
  {
    id: 'shadowed-name-in-an-export-equals-namespace',
    title: "A shadowed name in an `export =` module's namespace: by the namespace the API exports, never as a global",
    files: {
      'package.json': manifest('@fixture/sockets-cjs'),
      'tsconfig.json': tsconfig(),
      'src/ws.d.ts': `declare class WebSocket { onmessage: ((event: WebSocket.MessageEvent) => void) | null }
declare namespace WebSocket { interface MessageEvent { data: string } }
export = WebSocket
`,
      'src/index.ts': "import WebSocketAlias = require('./ws.js')\nexport {WebSocketAlias as WebSocket}\n",
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['WebSocket', 'WebSocket:constructor', 'WebSocket:instance:onmessage'],
    },
    signatures: {'WebSocket:instance:onmessage': 'onmessage: ((event: WebSocket.MessageEvent) => void) | null'},
  },
  {
    id: 'shadowed-name-from-an-export-equals-package',
    title: "A shadowed name from a default import of an `export =` package: the package's own member, without `default`",
    files: {
      'package.json': manifest('@fixture/events'),
      'tsconfig.json': tsconfig({esModuleInterop: true}),
      ...installed('@fixture/event-lib', 'declare namespace Lib { interface Event { value: string } }\nexport = Lib\n'),
      'src/index.ts': `import Lib from '@fixture/event-lib'
export type Event = Lib.Event
export interface Client { event: Lib.Event }
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['Client', 'Client:instance:event', 'Event'],
    },
    signatures: {'Client:instance:event': 'event: import("@fixture/event-lib").Event'},
  },
  {
    id: 'union-member-a-wider-member-absorbs',
    title: 'A union member another one absorbs (a literal beside its primitive), left out as the compiler leaves it out',
    files: {
      'package.json': manifest('@fixture/build'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `export type Target = string | string[]
export interface BuildOptions { target?: 'baseline' | Target | false; mode?: 'fast' | 'slow' | (string & {}); omitted?: boolean }
export interface Resolved extends Required<Omit<BuildOptions, 'omitted'>> {}
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': [
        'BuildOptions',
        'BuildOptions:instance:mode',
        'BuildOptions:instance:omitted',
        'BuildOptions:instance:target',
        'Resolved',
        'Resolved:instance:mode',
        'Resolved:instance:target',
        'Target',
      ],
    },
    sameAsChecked: ['BuildOptions:instance:target', 'Resolved:instance:target'],
    // \`string & {}\` keeps the literals beside it, as the compiler does.
    signatures: {'BuildOptions:instance:mode': 'mode?: "fast" | "slow" | string & {}'},
  },
  {
    id: 'shadowed-name-through-a-umd-global',
    title: "A shadowed name through a dependency's UMD global: by the package it declares, never its declaration file",
    files: {
      'package.json': manifest('@fixture/menus'),
      'tsconfig.json': tsconfig({lib: ['es2022', 'dom'], allowUmdGlobalAccess: true}),
      'node_modules/@types/umd-events/package.json': JSON.stringify({name: '@types/umd-events', version: '1.0.0', types: 'index.d.ts'}),
      'node_modules/@types/umd-events/index.d.ts': `export = Events
export as namespace Events
declare namespace Events { interface MouseEvent<T = Element> { target: T } }
`,
      'src/index.ts': 'export type MenuProps = { onSelect?: (event: Events.MouseEvent<HTMLAnchorElement>) => void }\n',
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['MenuProps'],
    },
    signatures: {MenuProps: 'type MenuProps = { onSelect?: (event: import("umd-events").MouseEvent<HTMLAnchorElement>) => void }'},
  },
  {
    id: 'shadowed-name-inside-a-dependency',
    title: "A shadowed name a dependency imports from a chunk it doesn't export: as the dependency writes it",
    files: {
      'package.json': manifest('@fixture/bundler'),
      'tsconfig.json': tsconfig(),
      'node_modules/@fixture/chunked/package.json': JSON.stringify({
        name: '@fixture/chunked',
        version: '1.0.0',
        type: 'module',
        exports: {'.': {types: './index.d.mts'}, './shared': {types: './shared/public.d.mts'}},
      }),
      'node_modules/@fixture/chunked/index.d.mts': "import {a as Options} from './shared/options-abc123.mjs'\nexport {type Options}\n",
      'node_modules/@fixture/chunked/shared/public.d.mts': 'export interface Mode { fast: boolean }\n',
      'node_modules/@fixture/chunked/shared/base-def456.d.mts': 'interface Options { compress?: boolean }\nexport {Options as B}\n',
      'node_modules/@fixture/chunked/shared/options-abc123.d.mts': `import {B as Options$1} from './base-def456.mjs'
import type {Mode as Options$2} from './public.mjs'
interface Options extends Options$1 { map?: string; mode?: Options$2 }
export {Options as a}
interface Mode { slow: boolean }
`,
      'src/index.ts': "export type {Options} from '@fixture/chunked'\n",
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['Options', 'Options:instance:compress', 'Options:instance:map', 'Options:instance:mode'],
    },
    signatures: {
      Options: 'interface Options extends Options$1',
      'Options:instance:mode': 'mode?: import("@fixture/chunked/shared").Mode',
    },
  },
  {
    id: 'shadowed-name-inside-a-lent-dependency',
    title: 'A shadowed name inside a dependency the checkout lends the revision: by the manifest the compiler read there',
    files: {
      'package.json': manifest('@fixture/lending'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export type {Options} from '@fixture/lent-chunks'\n",
    },
    lent: {
      'node_modules/@fixture/lent-chunks/package.json': JSON.stringify({
        name: '@fixture/lent-chunks',
        version: '1.0.0',
        type: 'module',
        exports: {'.': {types: './index.d.mts'}},
      }),
      'node_modules/@fixture/lent-chunks/index.d.mts': "import {a as Options} from './shared/options-abc123.mjs'\nexport {type Options}\n",
      'node_modules/@fixture/lent-chunks/shared/base-def456.d.mts': 'interface Options { compress?: boolean }\nexport {Options as B}\n',
      'node_modules/@fixture/lent-chunks/shared/options-abc123.d.mts': `import {B as Options$1} from './base-def456.mjs'
interface Options extends Options$1 { map?: string }
export {Options as a}
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['Options', 'Options:instance:compress', 'Options:instance:map'],
    },
    signatures: {Options: 'interface Options extends Options$1'},
  },
  {
    id: 'indexed-access-of-an-indexed-access',
    title: 'An indexed access of an indexed access, grouped only where the type it indexes binds looser',
    files: {
      'package.json': manifest('@fixture/graph'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `interface ClassNode { metadata: { type: 'provider' | 'controller' } }
type Node = ({ id: string } & ClassNode) | ({ id: string } & { metadata: { type: 'module' } })
export function insert(type: Exclude<Node['metadata']['type'], 'module'>, ids: Node['id'][]): void {}
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': ['insert'],
    },
    signatures: {
      insert:
        'insert(type: Exclude<({ id: string } & { metadata: { type: "controller" | "provider" } } | { id: string } & { metadata: { type: "module" } })["metadata"]["type"], "module">, ids: Array<({ id: string } & { metadata: { type: "controller" | "provider" } } | { id: string } & { metadata: { type: "module" } })["id"]>): void',
    },
  },
  {
    id: 'inferred-implicit-any-and-jsdoc-overloads',
    title: 'An inferred implicit `any`, and JSDoc `@overload`s in checked JavaScript, resolve',
    files: {
      'package.json': manifest('@fixture/pipes'),
      'tsconfig.json': tsconfig({noImplicitAny: false, allowJs: true, checkJs: true}),
      'src/index.ts': `export class ParseUUIDPipe {
  protected static patterns = {3: /a/, 4: /b/, all: /c/}
  protected isUUID(value: string, version: string = 'all') {
    const pattern = ParseUUIDPipe.patterns[version]
    return pattern?.test(value)
  }
}
export {fail} from './helpers.js'
export type {ActionFailure} from './public.js'
`,
      'src/public.ts': 'export interface ActionFailure<T = undefined> { status: number; data: T }\n',
      'src/helpers.js': `/**
 * @overload
 * @param {number} status
 * @returns {import('./public.js').ActionFailure<undefined>}
 */
/**
 * @overload
 * @param {number} status
 * @param {string} reason
 * @returns {never}
 */
/**
 * @param {number} status
 * @param {string} [reason]
 */
export function fail(status, reason) {
  if (reason) throw new Error(reason)
  return {status, data: undefined}
}
`,
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {
      '.': [
        'ActionFailure',
        'ActionFailure:instance:data',
        'ActionFailure:instance:status',
        'ParseUUIDPipe',
        'ParseUUIDPipe:constructor',
        'ParseUUIDPipe:instance:isUUID',
        'ParseUUIDPipe:static:patterns',
        'fail',
      ],
    },
    sameAsChecked: ['ParseUUIDPipe:instance:isUUID', 'fail'],
  },
  {
    id: 'unresolved-star-export',
    title: "`export *` from a module that isn't installed, directly and through a module of its own",
    files: {
      'package.json': manifest('@fixture/reexports'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': "export * from '@fixture/missing-schemas/v4'\nexport * from './runtime.js'\nexport function ok(): void {}\n",
      'src/runtime.ts': "export * from '@fixture/missing-runtime'\nexport const local = 1\n",
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("@fixture/missing-runtime")', 'import("@fixture/missing-schemas/v4")'],
    ids: {
      '.': ['* from "@fixture/missing-runtime"', '* from "@fixture/missing-schemas/v4"', 'local', 'ok'],
    },
    marked: {
      '* from "@fixture/missing-runtime"': ['import("@fixture/missing-runtime")'],
      '* from "@fixture/missing-schemas/v4"': ['import("@fixture/missing-schemas/v4")'],
    },
  },
  {
    id: 'unresolved-base-at-a-distance',
    title: "A base that resolves, built from one that doesn't",
    files: {
      'package.json': manifest('@fixture/inputs'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `import type {InputAttributes} from '@fixture/missing-dom'
export interface TextInputProps extends InputAttributes { block?: boolean }
export interface FilteredInputProps extends Partial<Omit<TextInputProps, 'onChange'>> { filter: string }
type Merged = TextInputProps & { extra: number }
export interface ViaAlias extends Merged { own: string }
export type TextInputAlias = InputAttributes & { block?: boolean }
export interface FilteredAlias extends Partial<Omit<TextInputAlias, 'onChange'>> { filter: string }
`,
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("@fixture/missing-dom")'],
    ids: {
      '.': [
        'FilteredAlias',
        'FilteredAlias:instance:filter',
        'FilteredInputProps',
        'FilteredInputProps:instance:block',
        'FilteredInputProps:instance:filter',
        'TextInputAlias',
        'TextInputProps',
        'TextInputProps:instance:block',
        'ViaAlias',
        'ViaAlias:instance:block',
        'ViaAlias:instance:extra',
        'ViaAlias:instance:own',
      ],
    },
    // No index signatures: a base that didn't resolve gives every key one, which no source declares.
    marked: {
      FilteredAlias: ['InputAttributes', 'TextInputAlias'],
      FilteredInputProps: ['InputAttributes'],
      TextInputAlias: ['InputAttributes'],
      TextInputProps: ['InputAttributes'],
      ViaAlias: ['InputAttributes'],
    },
  },
  {
    id: 'mutually-recursive-unexported-types',
    title: 'Unexported types that all name each other through one union',
    files: {
      'package.json': manifest('@fixture/drawing'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': recursiveTypes(RECURSIVE_KINDS, RECURSIVE_HELPERS),
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': Array.from({length: RECURSIVE_OPS}, (_, index) => `op${index}`)},
  },
  {
    id: 'unresolved-names-in-recursive-unexported-types',
    title: "Unexported types that name each other and types that aren't installed, used by many members",
    files: {
      'package.json': manifest('@fixture/canvas'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': `import type {Point, Handle} from '@fixture/missing-geometry'
type Helper = { owner: Element; next: Helper | null; at: Point }
type Shape = { type: 'shape'; parent: Element | null; helper: Helper; handle: Handle }
type Text = { type: 'text'; parent: Element | null; helper: Helper }
type Element = Shape | Text
export interface Scene { first: Element; second: { element: Element; at: Point }; plain: string }
export class Editor { select(element: Element): Helper | null { return null } clear(): void {} }
`,
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
    missingAmbient: ['import("@fixture/missing-geometry")'],
    ids: {
      '.': [
        'Editor',
        'Editor:constructor',
        'Editor:instance:clear',
        'Editor:instance:select',
        'Scene',
        'Scene:instance:first',
        'Scene:instance:plain',
        'Scene:instance:second',
      ],
    },
    // Each member is marked with what it met itself, though an earlier one met the same names.
    marked: {
      'Editor:instance:select': ['Handle', 'Point'],
      'Scene:instance:first': ['Handle', 'Point'],
      'Scene:instance:second': ['Handle', 'Point'],
    },
  },
  {
    id: 'nested-unexported-types',
    title: 'Deeply nested unexported types named many times over',
    files: {
      'package.json': manifest('@fixture/scene'),
      'tsconfig.json': tsconfig(),
      'src/index.ts': nestedTypes(NESTED_TYPES),
    },
    checked: 'extracts',
    syntaxFirst: 'extracts',
    ids: {'.': nestedIds(NESTED_TYPES)},
  },
]
