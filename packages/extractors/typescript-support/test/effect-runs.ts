// The checkouts and requests effect-di's fixtures run with, without the native Engine.
import {randomUUID} from 'node:crypto'
import {rmSync} from 'node:fs'
import {cp, mkdir, writeFile} from 'node:fs/promises'
import {createRequire} from 'node:module'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {installToolchain} from './helper.ts'

/** The workspace's root, where `typescript` and Effect 3 are installed: a checkout for a fixture that imports `effect`. */
export const checkout = fileURLToPath(new URL('../../../../', import.meta.url))
const require = createRequire(import.meta.url)
/** The installed Effect majors, by the workspace package that holds each. */
const effects = {3: 'effect', 4: 'effect4'} as const

/** What an installed Effect's declarations need: its manifest and `.d.ts` files, not its runtime or sources. */
const declarationsOnly = (directory: string) => (source: string) => {
  const relative = path.relative(directory, source).split(path.sep)
  if (relative[0] === 'src' || relative[0] === 'ai-docs') return false
  return !/\.(?:js|map|md)$/u.test(source)
}

/**
 * A repository checkout with TypeScript and each Effect installed where `installs` says (`node_modules/effect` for the
 * root project), as the project's package manager would, so a fixture imports `effect` and resolves that major.
 */
export async function checkoutWith(installs: Record<string, keyof typeof effects | Record<string, string>>): Promise<string> {
  const root = fileURLToPath(new URL(`./fixtures/.checkout-${randomUUID()}/`, import.meta.url))
  process.once('exit', () => rmSync(root, {recursive: true, force: true}))
  await installToolchain(root)
  for (const [at, effect] of Object.entries(installs)) {
    const target = path.join(root, at)
    if (typeof effect === 'object') {
      await mkdir(target, {recursive: true})
      for (const [name, text] of Object.entries(effect)) await writeFile(path.join(target, name), text)
      continue
    }
    const source = path.dirname(require.resolve(`${effects[effect]}/package.json`))
    await cp(source, target, {recursive: true, filter: declarationsOnly(source)})
  }
  return root
}

let effect4: Promise<string> | undefined
/** A checkout whose `effect` is Effect 4. */
export const effect4Checkout = (): Promise<string> => (effect4 ??= checkoutWith({'node_modules/effect': 4}))

/** A checkout whose root project resolves Effect 3 and whose `4` project resolves Effect 4. */
export const mixedCheckout = (): Promise<string> => checkoutWith({'node_modules/effect': 3, '4/node_modules/effect': 4})

/** A checkout whose `effect` is a release effect-di doesn't read. */
export const unsupportedCheckout = (): Promise<string> =>
  checkoutWith({
    'node_modules/effect': {
      'package.json': JSON.stringify({name: 'effect', version: '2.4.19', types: 'index.d.ts'}),
      'index.d.ts': 'export declare const Layer: unknown\n',
    },
  })

/** The helper invocation for a fixture's files, read with `installed`'s packages. */
export function effectRequest(fixture: string, files: string[], installed = checkout) {
  const root = fileURLToPath(new URL(`./fixtures/${fixture}/`, import.meta.url))
  const definition = {
    id: 'services',
    extractor: 'effect-di',
    renderer: 'dependency-injection',
    inputs: {tsconfig: 'tsconfig.json'},
  }
  return {
    extractor: 'effect-di' as const,
    files: [...files, 'tsconfig.json'],
    checkout: installed,
    input: {
      protocolVersion: 0 as const,
      projection: {id: definition.id, definition},
      repository: {
        root,
        mode: 'materialized' as const,
        revision: {
          kind: 'commit' as const,
          commit: 'fixture',
          ref: 'HEAD',
          dirty: false,
        },
      },
      capabilities: {trusted: false, network: false},
    },
  }
}

/** A fixture run: its fixture, the files it reads, and the checkout it reads them with. */
export interface EffectRun {
  readonly name: string
  readonly fixture: string
  readonly files: string[]
  readonly checkout?: () => Promise<string>
}

/** Every run of effect-di's fixtures in its tests. */
export const effectRuns: readonly EffectRun[] = [
  {name: 'effect', fixture: 'effect', files: ['orders.ts']},
  {name: 'effect-swap-before', fixture: 'effect-swap/before', files: ['app.ts']},
  {name: 'effect-swap-after', fixture: 'effect-swap/after', files: ['app.ts']},
  {name: 'effect-unresolved', fixture: 'effect-unresolved', files: ['app.ts', 'tags.ts']},
  {name: 'effect4-issue-874', fixture: 'effect4-issue-874', files: ['app.ts'], checkout: effect4Checkout},
  {name: 'effect4-exported-provision', fixture: 'effect4-exported-provision', files: ['app.ts'], checkout: effect4Checkout},
  {name: 'effect4', fixture: 'effect4', files: ['orders.ts'], checkout: effect4Checkout},
  {name: 'effect-parity-3', fixture: 'effect-parity/3', files: ['app.ts']},
  {name: 'effect-parity-4', fixture: 'effect-parity/4', files: ['app.ts'], checkout: effect4Checkout},
  {
    name: 'effect-parity-mixed',
    fixture: 'effect-parity',
    files: ['3/app.ts', '3/tsconfig.json', '4/app.ts', '4/tsconfig.json'],
    checkout: mixedCheckout,
  },
  {name: 'effect-unsupported', fixture: 'effect-unsupported', files: ['app.ts'], checkout: unsupportedCheckout},
  {name: 'effect4-unresolved', fixture: 'effect4-unresolved', files: ['app.ts', 'tags.ts'], checkout: effect4Checkout},
  {name: 'effect-identity', fixture: 'effect-identity', files: ['app.ts']},
  {name: 'effect-unresolved-composition', fixture: 'effect-unresolved-composition', files: ['app.ts']},
]
