// Bundles the drizzle-schema built-in into one self-contained file the CLI embeds and runs with the machine's Node.js
// (interim, until @githubnext/projections-drizzle publishes: .decisions/0102-built-ins-bundled-until-their-package-publishes.md).
// It is the built-in's entry (../drizzle-schema/src/run.ts), the library's snapshot reader, with the SDK, Drizzle Kit's up() and reconstruct(), and the rest of
// what it imports bundled in; at run time it imports only Node.js built-ins. The license of each third-party package it
// bundles is written at its top.
import {build} from 'esbuild'
import {readFileSync} from 'node:fs'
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

/** The name and version of each third-party package the bundle holds, from the manifests beside its input files. */
function packagesOf(inputs) {
  const found = new Map()
  for (const input of inputs) {
    const file = path.resolve(input)
    const at = file.lastIndexOf(`${path.sep}node_modules${path.sep}`)
    if (at < 0) continue
    const rest = file.slice(at + '/node_modules/'.length).split(path.sep)
    const name = rest[0]?.startsWith('@') ? `${rest[0]}/${rest[1]}` : rest[0]
    const manifest = JSON.parse(readFileSync(path.join(file.slice(0, at), 'node_modules', name, 'package.json'), 'utf8'))
    // A workspace package linked into node_modules is first-party (the SDK).
    if (!manifest.name?.startsWith('@githubnext/')) found.set(`${manifest.name}@${manifest.version}`, manifest)
  }
  return [...found.values()].toSorted((a, b) => a.name.localeCompare(b.name))
}

// Each bundled package is a vendored component in notices/notices.json, whose license files the CLI's
// THIRD_PARTY_NOTICES include (tools/scripts/crate-notices.mjs); the header below reads the same files, so the two
// can't differ, and a package at a version its entry doesn't name fails the build.
const repository = path.join(root, '../../..')
const vendored = JSON.parse(readFileSync(path.join(repository, 'notices/notices.json'), 'utf8')).vendored

/**
 * The packages drizzle-kit's own published files embed, in the parts of them that reach the bundle: each region its
 * build marks with the package it came from (`//#region ../node_modules/.pnpm/glob@8.1.0/…`). drizzle-kit publishes them
 * without their licenses, so their notices are given here too.
 */
function embeddedIn(files) {
  const found = new Map()
  for (const file of files) {
    for (const [, id] of readFileSync(file, 'utf8').matchAll(/^\/\/#region \S*node_modules\/\.pnpm\/([^/\s]+)\//gmu)) {
      const at = id.lastIndexOf('@')
      const name = id.slice(0, at).replace('+', '/')
      found.set(`${name}@${id.slice(at + 1)}`, {name, version: id.slice(at + 1)})
    }
  }
  return [...found.values()].toSorted((a, b) => a.name.localeCompare(b.name))
}

/** What a package's notice says beyond its license files, where they don't tell the whole story. */
const caveats = {
  'drizzle-kit':
    "Its npm package declares the MIT license and includes no license file, and its repository's LICENSE " +
    '(https://github.com/drizzle-team/drizzle-orm at v1.0.0-rc.6) is Apache-2.0, so that text is given below. ' +
    'The question is open upstream: https://github.com/drizzle-team/drizzle-orm/issues/6434.',
}

/** A bundled package's notice: its license, what bundling did to it, and its license files. */
function noticeOf({name, version}, embedded = false) {
  const entry = vendored.find(component => component.name === name)
  if (entry?.version !== version) {
    throw new Error(
      `The drizzle-schema helper bundles ${name}@${version}: list it at that version in notices/notices.json's vendored, with its license files in drizzle-typescript/notices/${name}/`,
    )
  }
  const files = entry.files.map(file => readFileSync(path.join(repository, entry.path, file), 'utf8').trim())
  // Apache-2.0 §4(b), for drizzle-kit, whose repository's license is Apache-2.0: the bundle is a modified form.
  const included = embedded
    ? `drizzle-kit's published files include ${name} ${version}, which this file includes as part of drizzle-kit (above).`
    : `Projections includes ${name} ${version} in this file, bundled by esbuild for the drizzle-schema built-in: ` +
      "esbuild joined its modules into one, renaming identifiers where they would collide and leaving out code drizzle-schema doesn't reach. " +
      'It is not minified, and nothing else is changed.'
  return [`${name} ${version} (${entry.license}).`, included, ...(caveats[name] ? [caveats[name]] : []), ...files].join('\n\n')
}

// The metafile's paths are `/`-separated on every platform: resolved, they are the platform's own.
const bundled = Object.entries(output.inputs)
  .filter(([, input]) => input.bytesInOutput > 0)
  .map(([file]) => path.resolve(file))
const kit = bundled.filter(file => file.includes(`${path.sep}drizzle-kit${path.sep}`))
const embedded = embeddedIn(kit)
if (!kit.length || !embedded.length) {
  throw new Error("The drizzle-schema helper found none of drizzle-kit's files, or none of the packages they embed, to give notices for")
}
const header = [
  'Projections drizzle-schema helper. Copyright GitHub, Inc. MIT License.',
  'Requires Node.js 20.19 or newer (22.12 or newer on Node.js 22). It bundles these packages, under their licenses:',
  ...packagesOf(bundled).map(manifest => noticeOf(manifest)),
  ...embedded.map(component => noticeOf(component, true)),
]
  .join('\n\n')
  .replaceAll('*/', '* /')
await writeFile(outfile, `/*\n${header}\n*/\n${await readFile(outfile, 'utf8')}`)
