// The engine's and the default comparator's JavaScript builds (`artifacts/*.factory.js`): binaryen's wasm2js compiles
// each WebAssembly module to an ES module that imports `env` and exports the instance's members, which this turns into
// one function expression, `(function (env) { … return exports })`, that a page without WebAssembly runs as a classic
// script (a page whose policy forbids `eval` can still add script elements), and minifies.
import {spawnSync} from 'node:child_process'
import {readFileSync, writeFileSync, mkdtempSync, rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {createRequire} from 'node:module'

const require = createRequire(import.meta.url)
const header = "import * as env from 'env';"
const instance = 'var retasmFunc = asmFunc('

/** wasm2js's ES module as a factory expression: its `asmFunc`, called with `env` by the function that wraps it. */
export function factorySource(module) {
  const start = module.indexOf(header)
  const end = module.indexOf(instance)
  if (start < 0 || end < start) throw new Error('wasm2js output changed shape: expected its env import and its asmFunc instance')
  return `(function (env) {\n${withGrowthCapacity(module.slice(start + header.length, end))}\nreturn asmFunc({env: env})\n})`
}

const memorySize = /function __wasm_memory_size\(\) \{\s*return buffer\.byteLength >> 16;\s*\}/u
const memoryGrow = /function __wasm_memory_grow\(pagesToAdd\) \{[^{}]*\{([^}]*)\}\s*return oldPages;\s*\}/u
const reallocation =
  /var newBuffer = new ArrayBuffer\(newPages << 16\);\s*var newHEAP8 = new Int8Array\(newBuffer\);\s*newHEAP8\.set\(HEAP8\);/u
const view = /= new (\w+Array)\(newBuffer\);/gu

/**
 * wasm2js's memory as it grows with spare capacity. wasm2js grows its memory into a new `ArrayBuffer` of exactly the
 * new size and copies the whole heap into it, so an allocator that grows a page at a time copies the heap on every
 * grow: seconds on a large comparison. Here the buffer at least doubles when it must grow, and a grow within its
 * capacity copies nothing. `memory.size` and every heap view keep exactly the pages WebAssembly asked for, so bounds and
 * traps are unchanged; only the exported `memory.buffer` may be longer. A grow clears the pages it adds, as WebAssembly's
 * does, so nothing written to the spare bytes through `memory.buffer` shows through.
 */
export function withGrowthCapacity(source) {
  const grow = memoryGrow.exec(source)
  if (!memorySize.test(source) || !grow || !reallocation.test(grow[1]) || !grow[1].includes('bufferView = HEAPU8;')) {
    throw new Error("wasm2js output changed shape: expected its memory's size and grow functions")
  }
  const body = grow[1]
    .replace(reallocation, 'var newBuffer = __wasm_memory_capacity(oldPages, newPages);')
    .replaceAll(view, '= new $1(newBuffer, 0, newPages * 65536 / $1.BYTES_PER_ELEMENT);')
    .replace('bufferView = HEAPU8;', 'bufferView = HEAPU8;\n   memoryPages = newPages;')
  const capacity = `var memoryPages = buffer.byteLength >> 16;

 function __wasm_memory_size() {
  return memoryPages;
 }

 function __wasm_memory_capacity(oldPages, newPages) {
  if (buffer.byteLength >= newPages * 65536) {
   new Uint8Array(buffer, oldPages * 65536, (newPages - oldPages) * 65536).fill(0);
   return buffer;
  }
  var grown;
  try {
   grown = new ArrayBuffer(Math.min(65535, Math.max(newPages, oldPages * 2)) * 65536);
  } catch (error) {
   grown = new ArrayBuffer(newPages * 65536);
  }
  new Uint8Array(grown).set(new Uint8Array(buffer, 0, oldPages * 65536));
  return grown;
 }`
  return source.replace(memorySize, () => capacity).replace(grow[1], () => body)
}

/** Compiles `wasm` to a minified factory expression at `out`. */
export async function buildFactory(wasm, out) {
  const directory = mkdtempSync(join(tmpdir(), 'projections-wasm2js-'))
  try {
    const compiled = join(directory, 'module.mjs')
    const features = ['--enable-bulk-memory', '--enable-nontrapping-float-to-int', '--enable-sign-ext', '--enable-mutable-globals']
    const result = spawnSync(process.execPath, [require.resolve('binaryen/bin/wasm2js'), wasm, '-O2', ...features, '-o', compiled], {
      stdio: 'inherit',
    })
    if (result.error) throw result.error
    if (result.status !== 0) throw new Error(`wasm2js failed on ${wasm}`)
    const {transform} = await import('esbuild')
    // A bare expression is dead code to the minifier, so it minifies the factory as a declaration's value.
    const {code} = await transform(`var factory = ${factorySource(readFileSync(compiled, 'utf8'))}`, {minify: true, loader: 'js'})
    const declared = /^var factory=(.*);\n$/su.exec(code)
    if (!declared) throw new Error('esbuild output changed shape: expected one declaration of the factory')
    writeFileSync(out, declared[1])
  } finally {
    rmSync(directory, {recursive: true, force: true})
  }
}
