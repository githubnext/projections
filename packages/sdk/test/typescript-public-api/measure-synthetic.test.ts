// Synthetic half of the `printed`-by-default measurement: every non-breaking edit of the oracle's catalogue, plus more
// additive and compatible edits to the same package, compared without and with the stage. Not a test.
import path from 'node:path'
import test from 'node:test'
import {BASE, CATALOGUE, ENTRYPOINTS, mutated, type Mutation} from './catalogue.ts'
import {verdict} from './oracle.ts'
import {scratch, writePackage} from './package.ts'
import {
  analyze,
  defaults,
  type ExtractorContext,
  printed as printedStage,
  run,
  TYPESCRIPT_PUBLIC_API,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {realpathSync} from 'node:fs'
import {fileURLToPath} from 'node:url'

const checkout = realpathSync(fileURLToPath(new URL('../../../../', import.meta.url)))

/** The built SDK's own composition, without or with `printed` added, whichever the build's `defaults()` holds. */
async function extractAt(root: string, files: string[], options: {entrypoints: Record<string, string>; printed: boolean}) {
  const definition = {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs: {entrypoints: options.entrypoints}}
  const context: ExtractorContext = {
    extractor: 'typescript-public-api',
    files,
    toolchain: {checkout},
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition},
      repository: {root, mode: 'materialized', revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false}},
      capabilities: {trusted: false, network: false},
    },
  }
  const base = defaults()
  const has = base.stages.some(stage => stage.name === TYPESCRIPT_PUBLIC_API.PRINTED)
  const bare = has ? base.without(TYPESCRIPT_PUBLIC_API.PRINTED) : base
  const pipeline = options.printed ? bare.after(TYPESCRIPT_PUBLIC_API.MEMBERS, printedStage()) : bare
  const {warnings: _, ...extraction} = (await run(await analyze(context), pipeline)) as any
  return extraction
}

const edit = (file: string, from: string, to: string) => ({file, from, to})

const EXTRA: Mutation[] = [
  {
    name: 'an optional property is added to an interface',
    edits: [edit('src/client.ts', '  retries: number\n', '  retries: number\n  label?: string\n')],
  },
  {name: 'a required property becomes optional', edits: [edit('src/client.ts', '  retries: number\n', '  retries?: number\n')]},
  {name: 'a union alias gains a member', edits: [edit('src/util.ts', "'debug' | 'info' | 'warn'", "'debug' | 'info' | 'warn' | 'error'")]},
  {
    name: 'a return type narrows',
    edits: [
      edit(
        'src/util.ts',
        'export function list(items: readonly string[]): string[] {',
        'export function list(items: readonly string[]): [string, ...string[]] | string[] {',
      ),
    ],
  },
  {
    name: 'a parameter is renamed',
    edits: [
      edit(
        'src/util.ts',
        'list(items: readonly string[]): string[] {\n  return [...items]',
        'list(values: readonly string[]): string[] {\n  return [...values]',
      ),
    ],
  },
  {
    name: 'a required parameter becomes optional',
    edits: [
      edit(
        'src/util.ts',
        'parse(text: string, level?: Level): string[] {\n  return level ? [level, text] : [text]',
        "parse(text: string = '', level?: Level): string[] {\n  return level ? [level, text] : [text]",
      ),
    ],
  },
  {
    name: 'an overload is added',
    edits: [
      edit(
        'src/client.ts',
        '  send(path: string, body: string): Promise<string>\n',
        '  send(path: string, body: string): Promise<string>\n  send(path: URL): Promise<string>\n',
      ),
      edit(
        'src/client.ts',
        "send(path: string, body?: string): Promise<string> {\n    return Promise.resolve(path + (body ?? ''))",
        "send(path: string | URL, body?: string): Promise<string> {\n    return Promise.resolve(String(path) + (body ?? ''))",
      ),
    ],
  },
  {
    name: 'an export is added',
    edits: [
      edit(
        'src/util.ts',
        'export const limits = {max: 10}\n',
        'export const limits = {max: 10}\nexport function trim(text: string): string {\n  return text.trim()\n}\n',
      ),
    ],
  },
  {
    name: 'a property is added to an exported constant',
    edits: [edit('src/util.ts', 'export const limits = {max: 10}', 'export const limits = {max: 10, min: 0}')],
  },
  {
    name: 'a static member is added',
    edits: [
      edit(
        'src/client.ts',
        "  static readonly version: string = '1'\n",
        "  static readonly version: string = '1'\n  static create(options: ClientOptions): Client {\n    return new Client(options)\n  }\n",
      ),
    ],
  },
  {
    name: 'a type parameter gains a default',
    edits: [edit('src/client.ts', 'export class Outer<T> {', 'export class Outer<T = unknown> {')],
  },
  {
    name: 'a namespace gains a member',
    edits: [edit('src/merged.ts', '  export const version = 1\n', '  export const version = 1\n  export const name = "run"\n')],
  },
  {
    name: 'a merged constant gains a method',
    edits: [
      edit('src/merged.ts', '    return {host}\n  },\n', '    return {host}\n  },\n  empty(): Companion {\n    return {host: ""}\n  },\n'),
    ],
  },
  {
    name: 'a JSDoc comment is added',
    edits: [edit('src/util.ts', 'export function list(', '/** Copies the items. */\nexport function list(')],
  },
  {name: 'an implementation body changes', edits: [edit('src/util.ts', '  return [...items]', '  return items.slice()')]},
]

test('measure', async t => {
  const root = scratch(t, 'measure-')
  const side = async (name: string, files: Record<string, string>, printed: boolean) =>
    extractAt(path.join(root, `${name}-${printed}`), writePackage(path.join(root, `${name}-${printed}`), files), {
      entrypoints: ENTRYPOINTS,
      printed,
    })
  const before = {without: await side('base', BASE, false), with: await side('base', BASE, true)}
  const controls = CATALOGUE.filter(mutation => mutation.probe === undefined)
  const rows = []
  for (const [index, mutation] of [...controls, ...EXTRA].entries()) {
    const files = mutated(BASE, mutation)
    const without = await verdict(before.without, await side(`m${index}`, files, false))
    const withPrinted = await verdict(before.with, await side(`m${index}`, files, true))
    rows.push({name: mutation.name, control: index < controls.length, without: without.levels, with: withPrinted.levels})
  }
  process.stdout.write(`MEASURE ${JSON.stringify(rows)}\n`)
})
