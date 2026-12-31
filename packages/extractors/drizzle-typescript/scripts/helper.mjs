// Bundles the drizzle-schema built-in into one self-contained file the CLI embeds and runs with the machine's Node.js
// (interim, until @githubnext/projections-drizzle publishes: .decisions/0102-built-ins-bundled-until-their-package-publishes.md).
// It is the built-in's entry (../drizzle-schema/src/run.ts), the library's snapshot reader, with the SDK, Drizzle Kit's up() and reconstruct(), and the rest of
// what it imports bundled in; at run time it imports only Node.js built-ins. The license of each third-party package it
// bundles is written at its top.
import {build} from 'esbuild'
import {existsSync, readdirSync, readFileSync} from 'node:fs'
import {mkdir, readFile, rm, writeFile} from 'node:fs/promises'
import {createRequire} from 'node:module'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const outdir = path.join(root, 'dist/helper')
const outfile = path.join(outdir, 'drizzle-schema.mjs')
await rm(outdir, {recursive: true, force: true})
await mkdir(outdir, {recursive: true})

const result = await build({
  // The built-in's own entry, beside its Rust crate: its library's run(), imported by its public name.
  entryPoints: [path.join(root, '../drizzle-schema/src/run.ts')],
  outfile,
  bundle: true,
  platform: 'node',
  format: 'esm',
  // The helper runs on the machine's Node.js 20.19 or newer (22.12 on 22), not on Projections' own; it says so on an older one.
  target: 'node20',
  metafile: true,
  treeShaking: true,
  // ESM builds first: a UMD build (jsonc-parser's) requires its own modules at run time, outside the bundle.
  mainFields: ['module', 'main'],
  legalComments: 'none',
  logLevel: 'warning',
  // Drizzle Kit's chunks import Node.js built-ins by their bare names; CommonJS packages bundled into ESM need require.
  banner: {js: "import {createRequire as __projectionsRequire} from 'node:module';const require = __projectionsRequire(import.meta.url);"},
  plugins: [
    {
      name: 'node-builtins',
      setup(context) {
        const builtins = new Set(createRequire(import.meta.url)('node:module').builtinModules)
        // eslint-disable-next-line regexp/require-unicode-regexp -- esbuild runs plugin filters in Go's regexp engine, which has no u flag.
        context.onResolve({filter: /^[a-z_]+(\/[a-z_]+)?$/}, ({path: specifier}) =>
          builtins.has(specifier) ? {path: `node:${specifier}`, external: true} : undefined,
        )
        // Drizzle Kit's database drivers and Studio, which up() and reconstruct() never reach: left out here, and the
        // check below fails the build if one is still imported once the rest is shaken off.
        // eslint-disable-next-line regexp/require-unicode-regexp -- esbuild runs plugin filters in Go's regexp engine, which has no u flag.
        context.onResolve({filter: /^[^./]/}, ({path: specifier, importer}) =>
          importer.includes(`${path.sep}drizzle-kit${path.sep}`) && !specifier.startsWith('node:') && !builtins.has(specifier)
            ? {path: specifier, external: true}
            : undefined,
        )
      },
    },
  ],
})

const output = result.metafile.outputs[path.relative(process.cwd(), outfile)] ?? Object.values(result.metafile.outputs)[0]
const external = output.imports.filter(item => item.external && !item.path.startsWith('node:'))
if (external.length) {
  throw new Error(`The drizzle-schema helper may import only Node.js built-ins, not ${external.map(item => item.path).join(', ')}`)
}

/** The package directory an input file is in, and its name, for each third-party package the bundle holds. */
function packagesOf(inputs) {
  const found = new Map()
  for (const input of inputs) {
    const file = path.resolve(input)
    const at = file.lastIndexOf(`${path.sep}node_modules${path.sep}`)
    if (at < 0) continue
    const rest = file.slice(at + '/node_modules/'.length).split(path.sep)
    const name = rest[0]?.startsWith('@') ? `${rest[0]}/${rest[1]}` : rest[0]
    const directory = path.join(file.slice(0, at), 'node_modules', name)
    const manifest = JSON.parse(readFileSync(path.join(directory, 'package.json'), 'utf8'))
    // A workspace package linked into node_modules is first-party (the SDK).
    if (!manifest.name?.startsWith('@githubnext/')) {
      found.set(`${manifest.name}@${manifest.version}`, {name: manifest.name, directory, manifest})
    }
  }
  return [...found.entries()].toSorted(([a], [b]) => a.localeCompare(b))
}

/** The license file of a bundled package: its own, or, for one that ships none, the upstream file in notices/. */
function licenseOf(name, directory) {
  const own = readdirSync(directory).find(file => /^licen[cs]e/iu.test(file))
  if (own) return path.join(directory, own)
  const upstream = path.join(root, 'notices', name, 'LICENSE')
  if (existsSync(upstream)) return upstream
  throw new Error(`${name} has no license file to bundle with the drizzle-schema helper: add its upstream one to notices/${name}/`)
}

const notices = []
for (const [id, {name, directory, manifest}] of packagesOf(Object.keys(result.metafile.inputs))) {
  notices.push(`${id} (${manifest.license}):\n\n${readFileSync(licenseOf(name, directory), 'utf8').trim()}`)
}
const header = [
  'Projections drizzle-schema helper. Copyright GitHub, Inc. MIT License.',
  'Requires Node.js 20.19 or newer (22.12 or newer on Node.js 22). It bundles these packages, under their licenses:',
  ...notices,
]
  .join('\n\n')
  .replaceAll('*/', '* /')
await writeFile(outfile, `/*\n${header}\n*/\n${await readFile(outfile, 'utf8')}`)
