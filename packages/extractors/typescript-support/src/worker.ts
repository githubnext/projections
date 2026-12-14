import {realpath, stat} from 'node:fs/promises'
import path from 'node:path'
import {parseJson} from './json/parse.js'
import {validateDefinition} from './json/definition.js'
import type {ExtractorRequest} from './types.js'
import {collectBuiltin} from './catalog.js'
import {HELPER_OPTIONS_START} from './constants.js'
import {onlyOption} from './options.js'
import {workerIds} from './ids.js'
import {record} from './shared.js'
import {failureOf} from './report.js'
import {revisionFiles} from './listing.js'

/** The oldest Node.js release the helper supports: the oldest Node.js release still maintained upstream. */
export const MINIMUM_NODE = 20

async function main(): Promise<void> {
  const major = Number.parseInt(process.versions.node, 10)
  if (!(major >= MINIMUM_NODE)) {
    throw new Error(
      `The Projections TypeScript helper requires Node.js ${MINIMUM_NODE} or newer; \`node\` on PATH is ${process.version}. Use the Node.js version the project's own build uses.`,
    )
  }
  const chunks: Buffer[] = []
  let length = 0
  for await (const chunk of process.stdin) {
    const bytes = Buffer.from(chunk as Uint8Array)
    length += bytes.length
    if (length > 2 * 1024 * 1024) throw new Error('Extractor request exceeds 2 MiB')
    chunks.push(bytes)
  }
  const input = record(parseJson(Buffer.concat(chunks).toString('utf8')), 'Extractor request')
  if (input.protocolVersion !== 0) throw new Error('Unsupported extractor request protocol')
  const projection = record(input.projection, 'projection')
  const definition = validateDefinition(projection.definition)
  // The extractor comes from the invocation, as for every extractor process: a
  // definition may name it as a built-in or run it through a command.
  const extractor = workerIds.find(id => id === process.argv[2])
  if (extractor === undefined) throw new Error(`The Node extractor helper does not implement ${String(process.argv[2])}`)
  const repository = record(input.repository, 'repository')
  const revision = record(repository.revision, 'repository.revision')
  const capabilities = record(input.capabilities, 'capabilities')
  if (
    projection.id !== definition.id ||
    (repository.mode !== undefined &&
      repository.mode !== 'materialized' &&
      repository.mode !== 'in-place' &&
      repository.mode !== 'workspace') ||
    typeof repository.root !== 'string' ||
    !path.isAbsolute(repository.root) ||
    typeof revision.commit !== 'string' ||
    (revision.kind !== 'commit' && revision.kind !== 'working-tree') ||
    typeof revision.ref !== 'string' ||
    typeof revision.dirty !== 'boolean' ||
    typeof capabilities.trusted !== 'boolean' ||
    typeof capabilities.network !== 'boolean' ||
    (repository.project !== undefined &&
      (typeof repository.project !== 'string' || path.isAbsolute(repository.project) || repository.project.split(/[\\/]/u).includes('..')))
  ) {
    throw new Error('Invalid extractor worker request')
  }
  // The definition's project is the root the helper sees: its paths and inputs are relative to it.
  const root = repository.project ? path.join(repository.root, repository.project) : repository.root
  const request: ExtractorRequest = {
    protocolVersion: 0,
    projection: {id: definition.id, definition},
    repository: {
      mode: repository.mode ?? 'materialized',
      root,
      revision: {commit: revision.commit, kind: revision.kind, ref: revision.ref, dirty: revision.dirty},
    },
    capabilities: {trusted: capabilities.trusted, network: capabilities.network},
  }
  const checkout = process.argv[3]
  if (typeof checkout !== 'string' || !path.isAbsolute(checkout) || !(await stat(checkout)).isDirectory()) {
    throw new Error('Usage: extractor.mjs <extractor> <absolute repository checkout>')
  }
  const toolchain = {checkout: await realpath(checkout)}
  const extraction = await collectBuiltin({
    extractor,
    input: request,
    files: await revisionFiles(repository.root, root, request.repository.mode),
    toolchain,
    only: onlyOption(process.argv.slice(HELPER_OPTIONS_START)),
  })
  // Decoding, normalization and hashing belong solely to the native CLI's Engine.
  // Application code an extractor loads may leave timers or sockets open; the
  // extraction is complete once it is written.
  process.stdout.write(JSON.stringify(extraction), () => process.exit(0))
}

main().catch((error: unknown) => {
  // Loaded application code may hold the process open; the failure is final once reported.
  const failure = failureOf(error)
  // Its failure report goes on stdout, where the extractor reads it (an SDK's `fail`), whole before the process exits;
  // the full explanation goes to stderr.
  process.stdout.write(failure.report(), () => {
    process.stderr.write(`${failure.message}\n`, () => process.exit(1))
  })
})
