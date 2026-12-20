// The stage rules' Rust reader (see stages.mjs): a library's stage names and the factories that build them, those a
// custom extractor can name through the crate's root (stages-rust-modules.mjs), and where it reads the definition's
// inputs, from source and without a toolchain.
import {rustLibraryModules, rustReach} from './stages-rust-modules.mjs'
import {lineAt, matching} from './stages-text.mjs'

export {rustLibraryCode} from './stages-rust-code.mjs'
export {rustLibraryModules, rustReach, rustUseTree} from './stages-rust-modules.mjs'

/** A public stage name: `pub const STAGE_<NAME>: &str`. */
const stageConstant = /\bpub\s+const\s+(STAGE_\w+)\s*:\s*&\s*(?:'static\s+)?str\b/gu

/** A public function, not `pub(crate)`: its name. */
const publicFunction = /\bpub\s+(?:(?:const|async|unsafe)\s+)*fn\s+(\w+)/gu

/** What follows a factory's parameters: `-> Stage`, by path or not, with its generics, before its body. */
const returnsStage = /^\s*->\s*(?:\w+::)*Stage\b(?!\s*::)/u

/** Each public function with a body in `masked` code: `{name, open, close, stage}`, `stage` whether it returns a `Stage`. */
export function rustFunctions(masked) {
  const out = []
  for (const found of masked.matchAll(publicFunction)) {
    let at = found.index + found[0].length
    const generics = /^\s*</u.exec(masked.slice(at))
    if (generics) at = matching(masked, at + generics[0].length - 1, '<', '>')
    const parameters = masked.indexOf('(', at)
    if (parameters < 0) continue
    const afterParameters = matching(masked, parameters, '(', ')')
    const open = masked.indexOf('{', afterParameters)
    const semicolon = masked.indexOf(';', afterParameters)
    if (open < 0 || (semicolon >= 0 && semicolon < open)) continue
    const stage = returnsStage.test(masked.slice(afterParameters))
    out.push({name: found[1], open, close: matching(masked, open, '{', '}'), stage})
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

/** The library's entry declaration: `pub fn main`, which runs a composition as an extractor and may read the inputs. */
const entry = 'main'

/** The stage facts of a Rust library (see stages.mjs). */
export function rustStages(repo, library) {
  const names = []
  const built = new Set()
  const reads = []
  const modules = rustLibraryModules(repo, library)
  const reached = rustReach(modules)
  for (const {path, file, masked, code} of modules) {
    for (const [, name] of masked.matchAll(stageConstant)) if (reached(path, name)) names.push(name)
    const functions = rustFunctions(masked)
    for (const {name, open, close, stage} of functions) {
      if (!stage || !reached(path, name)) continue
      for (const [used] of masked.slice(open, close).matchAll(/\bSTAGE_\w+/gu)) built.add(used)
    }
    // The options module (`options.rs`, `options/`, or an inline `mod options`) parses the inputs.
    if (path.includes('options')) continue
    const entries = functions.filter(({name}) => name === entry)
    for (const pattern of inputReads) {
      for (const read of code.matchAll(pattern)) {
        if (entries.some(({open, close}) => read.index > open && read.index < close)) continue
        reads.push({file, line: lineAt(code, read.index), text: read[0].trim()})
      }
    }
  }
  return {names, built, reads}
}
