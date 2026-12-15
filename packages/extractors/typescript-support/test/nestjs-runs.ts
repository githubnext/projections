// The revisions and requests nestjs-di's fixtures run with, without the native Engine.
import {randomUUID} from 'node:crypto'
import {rmSync} from 'node:fs'
import {cp, rm} from 'node:fs/promises'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {installPackages} from './helper.ts'

const fixtures = fileURLToPath(new URL('../../nestjs-di/tests/fixtures/', import.meta.url))
const scratch = fileURLToPath(new URL('./fixtures/', import.meta.url))
const packages = ['@nestjs/core', '@nestjs/common', 'reflect-metadata', 'rxjs', 'typescript']

let prepared: Promise<string> | undefined
/**
 * One repository checkout with the application's packages installed; revisions are materialized beside it without
 * `node_modules`, as the CLI materializes them.
 */
export function nestCheckout(): Promise<string> {
  prepared ??= (async () => {
    const directory = path.join(scratch, `.toolchain-nestjs-output-${process.pid}`)
    await rm(directory, {recursive: true, force: true})
    await installPackages(directory, packages)
    // An exit listener runs synchronously: work it starts asynchronously never finishes.
    process.once('exit', () => rmSync(directory, {recursive: true, force: true}))
    return directory
  })()
  return prepared
}

/** A materialized revision of the fixture application with `overlays` (fixture directories) copied over it. */
export async function nestRevision(overlays: readonly string[]): Promise<string> {
  const root = path.join(scratch, `.checkout-${randomUUID()}`)
  process.once('exit', () => rmSync(root, {recursive: true, force: true}))
  for (const overlay of ['app', ...overlays]) await cp(path.join(fixtures, overlay), root, {recursive: true})
  return root
}

/** The helper invocation for a revision, as the native CLI sends it. */
export function nestRequest(root: string, inputs: Record<string, string>, trusted: boolean) {
  return {
    protocolVersion: 0,
    projection: {id: 'services', definition: {id: 'services', extractor: 'nestjs-di', renderer: 'dependency-injection', inputs}},
    repository: {root, revision: {kind: 'working-tree', ref: 'WORKTREE', commit: 'fixture', dirty: false}},
    capabilities: {trusted, network: false},
  }
}

/** A fixture run: the fixture directories over the application, its inputs, and whether it runs trusted. */
export interface NestRun {
  readonly name: string
  readonly overlays: readonly string[]
  readonly inputs: Record<string, string>
  readonly trusted: boolean
}

/** Every fixture and input nestjs-di's goldens hold, failures included. */
export const nestRuns: readonly NestRun[] = [
  {name: 'nestjs-app', overlays: [], inputs: {}, trusted: true},
  {name: 'nestjs-after', overlays: ['after'], inputs: {}, trusted: true},
  {name: 'nestjs-all', overlays: [], inputs: {include: 'all'}, trusted: true},
  {name: 'nestjs-module', overlays: [], inputs: {module: 'src/app.module.ts#AppModule', tsconfig: 'tsconfig.json'}, trusted: true},
  {
    name: 'nestjs-random-tokens',
    overlays: ['random-tokens'],
    inputs: {module: 'src/root.module.ts#RootModule', include: 'all'},
    trusted: true,
  },
  // A class registered as a controller and a provider of one module: the controller's registration is the one drawn.
  {name: 'nestjs-dual-role', overlays: ['dual-role'], inputs: {}, trusted: true},
  // The controller's token provided as another class too, each injecting a `store` property of a different token.
  {name: 'nestjs-dual-role-alternate', overlays: ['dual-role-alternate'], inputs: {}, trusted: true},
  {name: 'nestjs-untrusted', overlays: [], inputs: {}, trusted: false},
  {name: 'nestjs-invalid-include', overlays: [], inputs: {include: 'some'}, trusted: true},
  {name: 'nestjs-invalid-module', overlays: [], inputs: {module: 'src/app.module.ts'}, trusted: true},
]
