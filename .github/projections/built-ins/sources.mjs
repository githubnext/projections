// The built-ins as their sources declare them, read from one revision's files: the catalog's extractors, each one's
// default renderer and golden outputs (the extractions its tests compare with), and each built-in renderer's build
// options (name, handles and declared nouns). Nothing is run, built or inferred from names.
import {keyLocation, sourceReader} from './literals.mjs'
import {paths} from './constants.mjs'

/** Strings a Rust source declares with `pattern`'s first group, distinct. */
function rustLiterals(texts, pattern) {
  return [...new Set(texts.flatMap(text => [...text.matchAll(pattern)].map(match => match[1])))]
}

/** The one value of `values`, or an error naming what `where` declares instead. */
function one(values, what, where) {
  if (values.length !== 1) throw new Error(`${where} declares ${values.length === 0 ? 'no' : values.join(', ')} ${what}, not one`)
  return values[0]
}

/** The catalog's extractors in published order: each one's ID, crate directory and default renderer. */
function catalogExtractors(read, list) {
  const catalog = read(paths.catalog)
  const manifest = read(paths.catalogManifest)
  if (catalog === undefined || manifest === undefined) return []
  const registry = catalog.slice(catalog.indexOf('registry!('))
  const crates = [...registry.matchAll(/projections_extractor_([a-z0-9_]+)\s*=>/gu)].map(
    match => `projections-extractor-${match[1].replaceAll('_', '-')}`,
  )
  const directories = new Map(
    [...manifest.matchAll(/^(projections-extractor-[a-z0-9-]+)\s*=\s*\{[^}\n]*\bpath\s*=\s*"([^"]+)"/gmu)].map(match => [
      match[1],
      `packages/extractors/${match[2].replace(/^\.\.\//u, '')}`,
    ]),
  )
  return crates.map(crate => {
    const directory = directories.get(crate)
    if (!directory) throw new Error(`${paths.catalogManifest} has no path for ${crate}`)
    const sources = list(`${directory}/src`).filter(file => file.endsWith('.rs'))
    const texts = sources.map(read)
    return {
      id: one(rustLiterals(texts, /pub const ID: &str = "([^"]+)";/gu), 'IDs', `${directory}/src`),
      path: directory,
      renderer: one(rustLiterals(texts, /\brenderer: "([^"]+)"/gu), 'renderers', `${directory}/src`),
      goldens: goldens(read, list(directory)),
    }
  })
}

/**
 * An extractor's golden outputs and the kinds each holds: the extractions under its test fixtures that its tests compare
 * a run with (`*.expected.json`, `expected.json` or `expected/*.json`). Other expected files, such as a list of routes,
 * aren't extractions and are left out.
 */
function goldens(read, files) {
  return files
    .filter(file => /\/tests?\/fixtures\//u.test(file) && /(?:^|\/|\.)expected(?:\.json$|\/[^/]+\.json$)/u.test(file))
    .toSorted()
    .flatMap(file => {
      const document = JSON.parse(read(file))
      if (!Array.isArray(document?.entities) || !Array.isArray(document.relationships)) return []
      const kinds = new Set()
      for (const collection of ['entities', 'relationships']) {
        for (const item of document[collection]) kinds.add(`${collection}:${item.kind}`)
      }
      return [{file, kinds}]
    })
}

/** Each built-in renderer package: its bundle name, the renderer names it handles and the nouns it declares. */
function rendererPackages(read, list, ts) {
  const reader = sourceReader(read, ts)
  const depth = paths.renderers.split('/').length + 1
  const directories = [
    ...new Set(
      list(paths.renderers)
        .map(file => file.split('/'))
        .filter(parts => parts.length > depth)
        .map(parts => parts.slice(0, depth).join('/')),
    ),
  ].toSorted()
  return directories.flatMap(directory => {
    const config = `${directory}/vite.config.ts`
    const options = reader.rendererConfig(config)
    if (!options) return []
    const nouns = reader.property(config, options, 'nouns')
    const nounAt = key => keyLocation(nouns, key)
    return [
      {
        name: reader.property(config, options, 'name'),
        path: directory,
        handles: reader.property(config, options, 'handles') ?? [],
        config,
        ...(nouns === undefined ? {} : {nouns, nounAt}),
      },
    ]
  })
}

/** Which built-ins declare their parts yet (`.built-ins.yaml`): by package directory, `declared` or `pending`. */
function partsStatus(read, parseYaml) {
  const text = read(paths.builtInsRatchet)
  if (text === undefined) return new Map()
  const ratchet = parseYaml(text) ?? {}
  // Older revisions name the declared parts under another key: whichever key isn't `pending`.
  const declared = ratchet.parts ?? Object.entries(ratchet).find(([key]) => key !== 'pending')?.[1] ?? {}
  return new Map([
    ...Object.keys(declared).map(name => [`packages/${name}`, 'declared']),
    ...(ratchet.pending ?? []).map(name => [`packages/${name}`, 'pending']),
  ])
}

/**
 * The built-ins of a revision, read through `read(file)` and `list(directory)` (repository-relative files under it),
 * with the TypeScript compiler's API (`ts`) and a YAML parser (`parseYaml`).
 */
export function builtIns({read, list, parseYaml, ts}) {
  const status = partsStatus(read, parseYaml)
  return {
    extractors: catalogExtractors(read, list).map(item => ({...item, parts: status.get(item.path)})),
    renderers: rendererPackages(read, list, ts).map(item => ({...item, parts: status.get(item.path)})),
  }
}

/**
 * A kind's entry in a renderer's declared nouns, as the kit looks it up: the collection's key (`entities:index`), else
 * the bare kind. Undefined when it declares neither.
 */
export function declaredEntry(nouns, collection, kind) {
  if (!nouns) return undefined
  const key = [`${collection}:${kind}`, kind].find(candidate => Object.hasOwn(nouns, candidate))
  return key === undefined ? undefined : {key, entry: nouns[key]}
}
