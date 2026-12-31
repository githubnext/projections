// Prisma's own schema parser, from the project's installed Prisma: the schema engine the `prisma` CLI ships as
// `build/prisma_schema_build_bg.wasm` (Prisma 5, 6 and 7), which its own `prisma validate` and `prisma generate` run.
// A Prisma project installs nothing else that parses schemas: `@prisma/internals`, `@prisma/get-dmmf` and
// `@prisma/prisma-schema-wasm` are separate packages it doesn't depend on. The CLI bundles the engine's JavaScript
// bindings, so this module is a minimal host for its wasm-bindgen interface instead. The engine runs in V8's
// WebAssembly sandbox and imports only functions that build errors and messages, so it can't read files, start
// programs or reach the network: V8 is that boundary, and the run's timeout limits how long it runs.
import {existsSync, readFileSync, realpathSync} from 'node:fs'
import path from 'node:path'
import {PrismaFailure} from '../failure.ts'
import {ENGINE_STACK_BYTES, ENGINE_STACK_WORDS, ENGINE_WORD_BYTES, OBJECT_HEAP_CONSTANTS, OBJECT_HEAP_RESERVED} from '../constants.ts'

/** The Prisma releases whose CLI ships the schema engine this host drives. */
export const SUPPORTED_PRISMA = '5.x, 6.x or 7.x'

/** A schema's files, each its repository-relative path and its text, as the engine takes them. */
export type SchemaFiles = readonly (readonly [path: string, text: string])[]

/** The project's Prisma schema engine: the two functions this reader calls, and which Prisma it came from. */
export interface SchemaEngine {
  /** The DMMF of the schema's files, as JSON; throws Prisma's validation errors. */
  readonly getDmmf: (files: SchemaFiles) => string
  /** The schema's configuration (datasources and generators), as JSON with its own `errors`. */
  readonly getConfig: (files: SchemaFiles) => string
  /** The `prisma` package version the engine came from. */
  readonly version: string
  /** How long compiling and starting the engine took, in milliseconds. */
  readonly loadMs: number
}

type Exports = Record<string, unknown> & {memory: WebAssembly.Memory}

/** Whether `inner` is `outer` or a path inside it. */
function within(outer: string, inner: string): boolean {
  const relative = path.relative(outer, inner)
  return relative === '' || (relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative))
}

/**
 * `directory`'s real path when it exists, else its absolute one: so the walk compares like with like. The native form,
 * which also expands Windows' short names (`RUNNER~1`), as the JavaScript one doesn't.
 */
function realDirectory(directory: string): string {
  try {
    return realpathSync.native(directory)
  } catch {
    return path.resolve(directory)
  }
}

/** `file`'s real path, which must stay within `boundary`'s: an installation linked from elsewhere is refused. */
function inside(boundary: string, file: string, what: string): string {
  const real = realpathSync.native(file)
  if (!within(realpathSync.native(boundary), real)) {
    throw new PrismaFailure(
      `The project's ${what} resolved outside the repository checkout (${real}): install Prisma in the repository itself. ` +
        'Projections never uses an installation above the checkout, a global one or NODE_PATH.',
    )
  }
  return real
}

/**
 * Where the project's `prisma` package is, and its version: the nearest `node_modules/prisma` from `from` up to
 * `boundary` (the repository checkout, else the project's root), and never above it. Node's resolution isn't used, so
 * neither `NODE_PATH`, global folders nor a folder above the checkout provides it, and a package linked from outside the
 * checkout is refused.
 */
export function locatePrisma(from: string, boundary: string = from): {directory: string; version: string} {
  // Real paths on both sides: a checkout reached through a link (`/var` and `/private/var` on macOS) is still itself.
  const top = realDirectory(boundary)
  for (let directory = realDirectory(from); within(top, directory); directory = path.dirname(directory)) {
    const manifest = path.join(directory, 'node_modules', 'prisma', 'package.json')
    if (existsSync(manifest)) {
      const real = inside(top, manifest, 'prisma package')
      const parsed: unknown = JSON.parse(readFileSync(real, 'utf8'))
      const version: unknown = typeof parsed === 'object' && parsed !== null ? Reflect.get(parsed, 'version') : undefined
      return {directory: path.dirname(real), version: typeof version === 'string' ? version : 'unknown'}
    }
    if (directory === top) break
  }
  throw new PrismaFailure(
    `@githubnext/projections-prisma reads Prisma schemas with the project's own Prisma CLI (${SUPPORTED_PRISMA}), which isn't installed in ${from} or a folder above it in the checkout. ` +
      "Install the project's dependencies (for example `npm ci`) before running Projections. Projections installs nothing.",
    {message: `No node_modules/prisma between ${from} and ${top}`},
  )
}

/** A wasm-bindgen host for one engine: the object heap (Prisma 5) or the externref table (Prisma 6 and 7). */
class Host {
  wasm: Exports | undefined
  panic: string | undefined
  readonly stack: boolean
  readonly table: string | undefined
  readonly heap: unknown[] = Array.from({length: OBJECT_HEAP_RESERVED})
  next: number
  readonly decoder = new TextDecoder('utf-8', {ignoreBOM: true, fatal: true})

  constructor(exported: ReadonlySet<string>) {
    this.stack = exported.has('__wbindgen_add_to_stack_pointer')
    this.table = ['__wbindgen_externrefs', '__wbindgen_export_0'].find(name => exported.has(name))
    // The object heap's first entries after the reserved ones are fixed constants.
    this.heap.push(undefined, null, true, false)
    this.next = this.heap.length
  }

  get exports(): Exports {
    if (!this.wasm) throw new Error('The Prisma schema engine is not started')
    return this.wasm
  }

  get externs(): WebAssembly.Table {
    const table = this.table === undefined ? undefined : this.exports[this.table]
    if (!(table instanceof WebAssembly.Table)) throw new TypeError('The Prisma schema engine has no externref table')
    return table
  }

  text(pointer: number, length: number): string {
    return this.decoder.decode(new Uint8Array(this.exports.memory.buffer, pointer >>> 0, length))
  }

  keep(value: unknown): unknown {
    if (!this.stack) return value
    if (this.next === this.heap.length) this.heap.push(this.heap.length + 1)
    const index = this.next
    this.next = Number(this.heap[index])
    this.heap[index] = value
    return index
  }

  take(index: number): unknown {
    if (this.stack) {
      const value = this.heap[index]
      if (index >= OBJECT_HEAP_RESERVED + OBJECT_HEAP_CONSTANTS) {
        this.heap[index] = this.next
        this.next = index
      }
      return value
    }
    const value: unknown = this.externs.get(index)
    this.function('__externref_table_dealloc')(index)
    return value
  }

  function(name: string): (...args: number[]) => unknown {
    const value = this.exports[name]
    if (typeof value !== 'function') throw new TypeError(`The Prisma schema engine exports no function ${name}`)
    return (...args: number[]): unknown => Reflect.apply(value, undefined, args)
  }

  initTable(): void {
    const table = this.externs
    const offset = table.grow(OBJECT_HEAP_CONSTANTS)
    table.set(0, undefined)
    for (const [index, value] of [undefined, null, true, false].entries()) table.set(offset + index, value)
  }

  /** The import `name` this host provides, or `undefined` for one it doesn't know. */
  provide(name: string): WebAssembly.ImportValue | undefined {
    if (name === '__wbindgen_error_new' || /^__wbg_Error_[0-9a-f]+$/u.test(name)) {
      return (pointer: number, length: number) => this.keep(new Error(this.text(pointer, length)))
    }
    if (/^__wbg_set_?message_[0-9a-f]+$/u.test(name)) {
      return (pointer: number, length: number) => {
        this.panic = this.text(pointer, length)
      }
    }
    if (name === '__wbindgen_throw' || /^__wbg___wbindgen_throw_[0-9a-f]+$/u.test(name)) {
      return (pointer: number, length: number) => {
        throw new Error(this.text(pointer, length))
      }
    }
    if (name === '__wbindgen_init_externref_table' && this.table) return () => this.initTable()
    return undefined
  }

  pass(value: string): [number, number] {
    const bytes = new TextEncoder().encode(value)
    const pointer = Number(this.function('__wbindgen_malloc')(bytes.length, 1)) >>> 0
    new Uint8Array(this.exports.memory.buffer, pointer, bytes.length).set(bytes)
    return [pointer, bytes.length]
  }

  /** The words a call returns: through the stack (Prisma 5) or as multiple values (Prisma 6 and 7). */
  words(name: string, params: string): number[] {
    const method = this.function(name)
    if (!this.stack) {
      const returned = method(...this.pass(params))
      return Array.isArray(returned) ? returned.map(Number) : []
    }
    const add = this.function('__wbindgen_add_to_stack_pointer')
    const pointer = Number(add(-ENGINE_STACK_BYTES))
    try {
      method(pointer, ...this.pass(params))
      const view = new DataView(this.exports.memory.buffer)
      return Array.from({length: ENGINE_STACK_WORDS}, (_, index) => view.getInt32(pointer + ENGINE_WORD_BYTES * index, true))
    } finally {
      add(ENGINE_STACK_BYTES)
    }
  }

  /** Calls `string -> Result<string, JsError>` (fallible) or `string -> string`. */
  call(name: string, params: string, fallible: boolean, label: string): string {
    let result: [number, number] | undefined
    try {
      const [pointer = 0, length = 0, error = 0, failed = 0] = this.words(name, params)
      if (fallible && failed) {
        const thrown = this.take(error)
        throw thrown instanceof Error ? thrown : new Error(String(thrown))
      }
      result = [pointer, length]
      return this.text(pointer, length)
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        throw new Error(`The Prisma schema engine in ${label} panicked${this.panic ? `: ${this.panic}` : ''}`, {cause: error})
      }
      throw error
    } finally {
      if (result) this.function('__wbindgen_free')(result[0], result[1], 1)
    }
  }
}

/**
 * The project's Prisma schema engine, compiled and started, resolved from `from` within `boundary` (`locatePrisma`).
 * It runs in V8's WebAssembly sandbox with no imports beyond building errors and messages.
 */
export function loadEngine(from: string, boundary: string = from): SchemaEngine {
  const started = performance.now()
  const prisma = locatePrisma(from, boundary)
  const label = `prisma ${prisma.version}`
  const wasm = path.join(prisma.directory, 'build/prisma_schema_build_bg.wasm')
  let bytes: Uint8Array<ArrayBuffer>
  try {
    bytes = new Uint8Array(readFileSync(inside(boundary, wasm, 'Prisma schema engine')))
  } catch (error) {
    if (error instanceof PrismaFailure) throw error
    throw new Error(
      `The project's ${label} ships no Prisma schema engine (build/prisma_schema_build_bg.wasm); @githubnext/projections-prisma reads Prisma ${SUPPORTED_PRISMA}`,
      {
        cause: error,
      },
    )
  }
  const module = new WebAssembly.Module(bytes)
  const exported = new Set(WebAssembly.Module.exports(module).map(item => item.name))
  const host = new Host(exported)
  const imports: Record<string, Record<string, WebAssembly.ImportValue>> = {}
  for (const item of WebAssembly.Module.imports(module)) {
    // Only functions: no memory, table or global of the host's reaches the engine.
    const value = item.kind === 'function' ? host.provide(item.name) : undefined
    if (value === undefined) {
      throw new Error(
        `Unsupported Prisma schema engine in ${label}: unknown ${item.kind} import ${item.module}.${item.name}; @githubnext/projections-prisma reads Prisma ${SUPPORTED_PRISMA}`,
      )
    }
    imports[item.module] = {...imports[item.module], [item.name]: value}
  }
  const absent = ['memory', 'get_dmmf', 'get_config', '__wbindgen_malloc', '__wbindgen_free'].filter(name => !exported.has(name))
  if (absent.length) throw new Error(`Unsupported Prisma schema engine in ${label}: it exports no ${absent.join(', ')}`)
  if (!host.stack && !host.table) throw new Error(`Unsupported Prisma schema engine in ${label}: no calling convention this host knows`)
  const instance = new WebAssembly.Instance(module, imports)
  const {memory} = instance.exports
  if (!(memory instanceof WebAssembly.Memory)) throw new TypeError(`Unsupported Prisma schema engine in ${label}: no memory`)
  host.wasm = {...instance.exports, memory}
  if (exported.has('__wbindgen_start')) host.function('__wbindgen_start')()
  return {
    getDmmf: files => host.call('get_dmmf', JSON.stringify({prismaSchema: files, noColor: true}), true, label),
    getConfig: files =>
      host.call(
        'get_config',
        JSON.stringify({prismaSchema: files, ignoreEnvVarErrors: true, env: {}, datasourceOverrides: {}}),
        false,
        label,
      ),
    version: prisma.version,
    loadMs: performance.now() - started,
  }
}
