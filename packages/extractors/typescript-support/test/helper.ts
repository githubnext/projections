// The bundled helper and a checkout to run it in, without the native Engine, so tests that only read the helper's own
// output run without it.
import {spawn} from 'node:child_process'
import {cp, mkdir} from 'node:fs/promises'
import {createRequire} from 'node:module'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

export const packageRoot = fileURLToPath(new URL('../', import.meta.url))
export const helper = path.join(packageRoot, 'dist/extractor.mjs')
const require = createRequire(import.meta.url)

/**
 * Installs the workspace's lockfile-pinned `typescript` into a repository checkout,
 * as the project's own package manager would.
 */
export async function installToolchain(checkout: string): Promise<string> {
  await mkdir(path.join(checkout, 'node_modules'), {recursive: true})
  const source = path.dirname(require.resolve('typescript/package.json'))
  await cp(source, path.join(checkout, 'node_modules/typescript'), {recursive: true})
  return checkout
}

/** Runs the bundled helper as the native CLI does: request on stdin, extraction on stdout. */
export async function runHelper(
  id: string,
  input: unknown,
  checkout: string,
  {node = process.execPath, args = [], options = []}: {node?: string; args?: string[]; options?: string[]} = {},
): Promise<{status: number | null; stdout: string; stderr: string}> {
  const child = spawn(node, [...args, helper, id, checkout, ...options], {stdio: ['pipe', 'pipe', 'pipe']})
  let stdout = ''
  let stderr = ''
  child.stdout.setEncoding('utf8').on('data', (chunk: string) => {
    stdout += chunk
  })
  child.stderr.setEncoding('utf8').on('data', (chunk: string) => {
    stderr += chunk
  })
  child.stdin.end(JSON.stringify(input))
  const status = await new Promise<number | null>((resolve, reject) => {
    child.once('error', reject)
    child.once('close', resolve)
  })
  return {status, stdout, stderr}
}
