// The stage rules' Rust reader (see stages.mjs): a library's modules, its stage names and factories, and where it reads
// the definition's inputs, from source and without a toolchain.
import {parent} from './paths.mjs'
import {rustItemEnd, rustLexeme, rustModules} from './rust.mjs'
import {lineAt, matching, optionsModule} from './stages-text.mjs'

const blank = text => text.replaceAll(/[^\n]/gu, ' ')

/** A literal `code` keeps: a name or a path (`"inputs"`, `"/inputs/paths"`), never text that could read as code. */
const keptLiteral = /^"[\w/.-]*"$/u

/**
 * A Rust file's code, its comments and test-only items (`#[cfg(test)]`) blanked, every line where it was: `masked` with
 * each literal a placeholder (`"7"`), so no brace or keyword in a string is code, and `code` with the literals that name
 * a key back (`"inputs"`), the others still placeholders.
 */
export function rustLibraryCode(source) {
  const literals = []
  let masked = source.replaceAll(rustLexeme, token => {
    if (token.startsWith('/')) return blank(token)
    literals.push(token)
    return `"${literals.length - 1}${token.replaceAll(/[^\n]/gu, '')}"`
  })
  const marker = /#\[cfg\(test\)\]/u
  for (let at = masked.search(marker); at >= 0; at = masked.search(marker)) {
    let item = at + '#[cfg(test)]'.length
    for (let next = /^\s*#\[[^\]]*\]/u.exec(masked.slice(item)); next; next = /^\s*#\[[^\]]*\]/u.exec(masked.slice(item))) {
      item += next[0].length
    }
    const end = rustItemEnd(masked, item)
    masked = masked.slice(0, at) + blank(masked.slice(at, end)) + masked.slice(end)
  }
  const restored = (placeholder, index) => (keptLiteral.test(literals[Number(index)]) ? literals[Number(index)] : placeholder)
  return {masked, code: masked.replaceAll(/"(\d+)\n*"/gu, restored)}
}

/** The library's modules, as files: `src/lib.rs` and each module it declares, through any depth (tests aside). */
export function rustLibraryFiles(repo, library) {
  const files = []
  const visit = file => {
    const source = repo.read(file)
    if (source === undefined || files.includes(file)) return
    files.push(file)
    const directory = /(?:^|\/)(?:lib|main|mod)\.rs$/u.test(file) ? parent(file) : file.slice(0, -'.rs'.length)
    for (const name of rustModules(source)) {
      const found = [`${directory}/${name}.rs`, `${directory}/${name}/mod.rs`].find(path => repo.read(path) !== undefined)
      if (found) visit(found)
    }
  }
  visit(`${library}/src/lib.rs`)
  return files
}

/** A public stage name: `pub const STAGE_<NAME>: &str`. */
const stageConstant = /\bpub\s+const\s+(STAGE_\w+)\s*:\s*&\s*(?:'static\s+)?str\b/gu

/** A public function, not `pub(crate)`: its name. */
const publicFunction = /\bpub\s+(?:(?:const|async|unsafe)\s+)*fn\s+(\w+)/gu

/** What follows a factory's parameters: `-> Stage`, by path or not, with its generics, before its body. */
const returnsStage = /^\s*->\s*(?:\w+::)*Stage\b(?!\s*::)/u

/** Each public function that returns a `Stage`, `{name, body}`, in `masked` code. */
export function rustFactories(masked) {
  const out = []
  for (const found of masked.matchAll(publicFunction)) {
    let at = found.index + found[0].length
    const generics = /^\s*</u.exec(masked.slice(at))
    if (generics) at = matching(masked, at + generics[0].length - 1, '<', '>')
    const parameters = masked.indexOf('(', at)
    if (parameters < 0) continue
    const afterParameters = matching(masked, parameters, '(', ')')
    if (!returnsStage.test(masked.slice(afterParameters))) continue
    const open = masked.indexOf('{', afterParameters)
    const semicolon = masked.indexOf(';', afterParameters)
    if (open < 0 || (semicolon >= 0 && semicolon < open)) continue
    out.push({name: found[1], body: masked.slice(open, matching(masked, open, '{', '}'))})
  }
  return out
}

/**
 * Reads of the definition's inputs: indexing it (`definition["inputs"]`, `cx.definition()["inputs"]`,
 * `request["definition"]["inputs"]`), `get` or `pointer` on it, an `inputs()` method, and the SDK's `input` helper.
 */
const inputReads = [
  /\bdefinition(?:\(\s*\))?\s*\[\s*"inputs"\s*\]/gu,
  /\[\s*"definition"\s*\]\s*\[\s*"inputs"\s*\]/gu,
  /\bdefinition(?:\(\s*\))?\s*\.\s*(?:get|pointer)\s*\(\s*"\/?inputs\b/gu,
  /\.\s*inputs\s*\(\s*\)/gu,
  /(?<!\bfn\s+)(?<![\w.])(?:\w+::)*input\s*\(/gu,
]

/** The stage facts of a Rust library (see stages.mjs). */
export function rustStages(repo, library) {
  const names = []
  const built = new Set()
  const reads = []
  const sources = `${library}/src/`
  for (const file of rustLibraryFiles(repo, library)) {
    const {masked, code} = rustLibraryCode(repo.read(file) ?? '')
    names.push(...[...masked.matchAll(stageConstant)].map(([, name]) => name))
    for (const {body} of rustFactories(masked)) {
      for (const [name] of body.matchAll(/\bSTAGE_\w+/gu)) built.add(name)
    }
    if (optionsModule(file.slice(sources.length), 'rs')) continue
    for (const pattern of inputReads) {
      for (const read of code.matchAll(pattern)) reads.push({file, line: lineAt(code, read.index), text: read[0].trim()})
    }
  }
  return {names, built, reads}
}
