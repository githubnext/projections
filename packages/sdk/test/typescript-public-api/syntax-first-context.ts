// How the syntax-first tests read a synthetic package (./syntax-first.ts): its request, the checkout that lends it
// `typescript`, and its extraction under an analysis.
import {cpSync, realpathSync} from 'node:fs'
import {createRequire} from 'node:module'
import path from 'node:path'
import type {TestContext} from 'node:test'
import {fileURLToPath} from 'node:url'
import {
  type AnalysisMode,
  extract,
  type Extraction,
  type ExtractorContext,
  type Json,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {scratch, writeFiles} from './package.ts'
import type {Files} from './syntax-first.ts'

// The repository's root, where the workspace installs `typescript`, as a project's checkout would.
export const repositoryCheckout = realpathSync(fileURLToPath(new URL('../../../../', import.meta.url)))

/**
 * A checkout of a fixture's own (`lent`), holding its files and the workspace's `typescript`, copied as a package
 * manager installs it: the extractor refuses a compiler that resolves outside the checkout.
 */
export function lendingCheckout(t: TestContext, id: string, lent: Files): string {
  const directory = scratch(t, `syntax-first-${id}-checkout-`)
  writeFiles(directory, lent)
  const compiler = path.dirname(createRequire(import.meta.url).resolve('typescript/package.json'))
  cpSync(compiler, path.join(directory, 'node_modules/typescript'), {recursive: true})
  return directory
}

/** The request for a package written at `root`: its tracked files, outside `node_modules`, and its inputs. */
export function contextFor(root: string, files: Files, inputs: Record<string, Json> | undefined, checkout: string): ExtractorContext {
  return {
    extractor: 'typescript-public-api',
    files: Object.keys(files).filter(file => !file.startsWith('node_modules/')),
    toolchain: {checkout},
    input: {
      protocolVersion: 0,
      projection: {
        id: 'api',
        definition: {
          id: 'api',
          extractor: 'typescript-public-api',
          renderer: 'api',
          inputs: inputs ?? {entrypoints: {'.': 'src/index.ts'}},
        },
      },
      repository: {root, mode: 'materialized', revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false}},
      capabilities: {trusted: false, network: false},
    },
  }
}

/** A package's extraction under `mode`, written to a scratch directory, or what failed. */
export async function extracted(
  t: TestContext,
  id: string,
  files: Files,
  inputs: Record<string, Json> | undefined,
  mode: AnalysisMode,
  checkout = repositoryCheckout,
): Promise<Extraction | Error> {
  const root = scratch(t, `syntax-first-${id}-`)
  writeFiles(root, files)
  try {
    return await extract(contextFor(root, files, inputs, checkout), undefined, {mode})
  } catch (error) {
    return error instanceof Error ? error : new Error(String(error))
  }
}

/** An entity's ID after the package (`.:Options:instance:app`), each part decoded. */
export const afterPackage = (id: string): string => id.split(':').slice(2).map(decodeURIComponent).join(':')
