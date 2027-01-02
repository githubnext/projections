// The built-ins check's TypeScript adapter (JavaScript too): a library is an export of the published SDK,
// and source is read with the TypeScript compiler.
import {importedPath, liveCode, nodesOf, scriptProgram, ts} from '../../test-evidence.mjs'
import {normalize, parent, scriptImports} from '../sources.mjs'
import {firstPartyScope, npmSdk, scriptFile} from '../names.mjs'
import {scriptStages} from '../stages-script.mjs'

/** Whether `specifier` is an export of one of `packages` (a first-party package's name and its manifest's `exports`). */
function packageExport(specifier, packages) {
  return Object.entries(packages).some(([name, exports]) => {
    if (specifier !== name && !specifier.startsWith(`${name}/`)) return false
    const entry = specifier === name ? '.' : `./${specifier.slice(name.length + 1)}`
    // A `null` target blocks the subpath, as Node reads it: no export.
    return typeof exports === 'object' && exports !== null && entry in exports && exports[entry] !== null
  })
}

export const typescript = {
  kind: 'npm',

  /** An npm specifier. */
  libraryKind: (repo, library) => library.startsWith('@'),

  /**
   * (a): an export of the published TypeScript SDK, or of a first-party extractor package of its own
   * (`@githubnext/projections-drizzle`), which the built-in's ecosystem installs as the SDK is installed.
   */
  libraryProblems(repo, library, context) {
    if (library.startsWith(`${npmSdk}/`) && `./${library.slice(npmSdk.length + 1)}` in context.sdkExports) return []
    if (packageExport(library, context.packageExports ?? {})) return []
    return [
      `${library} is not an export of ${npmSdk} (packages/sdk/package.json), the published TypeScript SDK, or of a first-party extractor package`,
    ]
  },

  ownsFile: file => scriptFile.test(file),

  /** (b) for one entry file: relative imports stay in the entry, first-party ones are public. */
  entryProblems(repo, file, source, declaration, context) {
    const problems = []
    for (const specifier of scriptImports(source)) {
      if (specifier.startsWith('.')) {
        const target = normalize(`${parent(file)}/${specifier}`)
        const inside = [...declaration.entry, ...declaration.library].some(
          path => path === target || path.replace(/\.[^./]+$/u, '') === target.replace(/\.[^./]+$/u, ''),
        )
        if (!inside) problems.push(`${file} imports ${specifier}, private code beside the entry rather than its library`)
      } else if (specifier.startsWith(firstPartyScope) || specifier === npmSdk) {
        // The whole specifier: a workspace the SDK bundles publishes only the entries the SDK re-exports, and an entry may
        // import its own library.
        if (!context.sdkBundled.has(specifier) && !declaration.library.includes(specifier)) {
          problems.push(`${file} imports ${specifier}, which ${npmSdk} doesn't publish`)
        }
      }
    }
    return problems
  },

  /** (c): whether code a test case runs names the composition through a library's import. */
  conformanceEvidence(repo, file, source, libraries, composition) {
    const path = `/${file}`
    const {checker, sourceFile} = scriptProgram(new Map([[path, source]]))
    const parsed = sourceFile(path)
    const live = liveCode(checker, parsed)
    const wanted = composition.replace(/\(\)$/u, '')
    const uses = nodesOf(parsed, node => ts.isIdentifier(node) || ts.isPropertyAccessExpression(node)).some(node => {
      const found = importedPath(checker, node)
      return found && libraries.includes(found.specifier) && found.path.join('.') === wanted && live.isLive(node)
    })
    return {test: live.any, uses}
  },

  testsThroughLibrary: (repo, file, source, library) => scriptImports(source).includes(library),

  /** (e) and (f), for an SDK extractor library: its stage names, the factories that build them and its reads of the inputs. */
  stages: scriptStages,
}
