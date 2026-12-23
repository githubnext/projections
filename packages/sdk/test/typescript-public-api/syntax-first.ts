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
}

const manifest = (name: string): string => JSON.stringify({name, type: 'module'})
const strict = {strict: true, module: 'nodenext', moduleResolution: 'nodenext', target: 'es2022', noEmit: true}
const tsconfig = (compilerOptions: Record<string, unknown> = {}, rest: Record<string, unknown> = {}): string =>
  JSON.stringify({compilerOptions: {...strict, skipLibCheck: true, ...compilerOptions}, include: ['src'], ...rest})
/** An installed package of declarations alone. */
const installed = (name: string, declarations: string): Files => ({
  [`node_modules/${name}/package.json`]: JSON.stringify({name, version: '1.0.0', types: 'index.d.ts'}),
  [`node_modules/${name}/index.d.ts`]: declarations,
})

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
`,
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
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
`,
    },
    checked: 'fails',
    syntaxFirst: 'extracts',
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
    marked: {Devtools: ['import("./Devtools.vue").Devtools']},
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
]
