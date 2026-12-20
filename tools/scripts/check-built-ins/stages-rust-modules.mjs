// The stage rules' Rust module tree (see stages-rust.mjs): a library's modules, file and inline, from `src/lib.rs`
// through each module it declares, and which of their public items a custom extractor can name through the crate's
// root: those in a module reached through `pub mod`s, a `pub use` of the module or a glob of it, or named by a `pub use`
// in a module so reached.
import {parent} from './paths.mjs'
import {rustLibraryCode} from './stages-rust-code.mjs'
import {matching} from './stages-text.mjs'

const blank = text => text.replaceAll(/[^\n]/gu, ' ')

/** A module declaration, file (`mod x;`) or inline (`mod x { … }`): whether it's `pub`, its name, and `;` or `{`. */
const moduleDeclaration = /\b(pub(?:\s*\([^)]*\))?\s+)?mod\s+(\w+)\s*([;{])/gu

/** `text` with only `[from, to)` kept, less each of `holes`, every line where it was. */
function only(text, from, to, holes) {
  let kept = blank(text.slice(0, from)) + text.slice(from, to) + blank(text.slice(to))
  for (const {open, close} of holes) kept = kept.slice(0, open) + blank(kept.slice(open, close)) + kept.slice(close)
  return kept
}

/** The modules `[from, to)` of `masked` declares itself, not those inside an inline module it declares. */
function declarations(masked, from, to) {
  const out = []
  for (const found of masked.slice(from, to).matchAll(moduleDeclaration)) {
    const at = from + found.index
    if (out.some(child => child.open !== undefined && at > child.open && at < child.close)) continue
    const child = {name: found[2], public: (found[1] ?? '').trim() === 'pub'}
    if (found[3] === '{') {
      child.open = at + found[0].length - 1
      child.close = matching(masked, child.open, '{', '}')
    }
    out.push(child)
  }
  return out
}

/**
 * The library's modules, each `{path, file, public, masked, code}`: `path` its names from the crate root (`[]` for
 * `lib.rs`), `public` whether it's declared `pub`, and its own code (`rustLibraryCode`), its inline modules' blanked.
 */
export function rustLibraryModules(repo, library) {
  const modules = []
  const files = new Set()
  const visit = (file, path, isPublic) => {
    const source = repo.read(file)
    if (source === undefined || files.has(file)) return
    files.add(file)
    const text = rustLibraryCode(source)
    const directory = /(?:^|\/)(?:lib|main|mod)\.rs$/u.test(file) ? parent(file) : file.slice(0, -'.rs'.length)
    const region = (from, to, here, publicHere, folder) => {
      const children = declarations(text.masked, from, to)
      const inline = children.filter(child => child.open !== undefined)
      modules.push({
        path: here,
        file,
        public: publicHere,
        masked: only(text.masked, from, to, inline),
        code: only(text.code, from, to, inline),
      })
      for (const child of children) {
        if (child.open !== undefined) {
          region(child.open + 1, child.close - 1, [...here, child.name], child.public, `${folder}/${child.name}`)
          continue
        }
        const found = [`${folder}/${child.name}.rs`, `${folder}/${child.name}/mod.rs`].find(candidate => repo.read(candidate) !== undefined)
        if (found) visit(found, [...here, child.name], child.public)
      }
    }
    region(0, text.masked.length, path, isPublic, directory)
  }
  visit(`${library}/src/lib.rs`, [], true)
  return modules
}

/** The top-level parts of a `use` group's inside (`a, b::{c, d}`), split at its commas outside braces. */
function parts(text) {
  const out = []
  let depth = 0
  let start = 0
  for (let at = 0; at < text.length; at++) {
    if (text[at] === '{') depth++
    else if (text[at] === '}') depth--
    else if (text[at] === ',' && depth === 0) {
      out.push(text.slice(start, at))
      start = at + 1
    }
  }
  return [...out, text.slice(start)].map(part => part.trim()).filter(Boolean)
}

const segments = text =>
  text
    .split('::')
    .map(segment => segment.trim())
    .filter(Boolean)

/** The paths one `use` tree names, each `{path, glob}`: `a::{b, c::*}` is `a::b` and a glob of `a::c`. */
export function rustUseTree(text, prefix = []) {
  const tree = text.trim()
  const brace = tree.indexOf('{')
  if (brace >= 0 && tree.endsWith('}')) {
    const base = [...prefix, ...segments(tree.slice(0, brace))]
    return parts(tree.slice(brace + 1, -1)).flatMap(part => rustUseTree(part, base))
  }
  const path = [...prefix, ...segments(tree.split(/\s+as\s+/u)[0])]
  if (path.at(-1) === '*') return [{path: path.slice(0, -1), glob: true}]
  if (path.at(-1) === 'self') return [{path: path.slice(0, -1), glob: false}]
  return [{path, glob: false}]
}

/** `path`, as a `use` in the module at `here` writes it, from the crate root. */
function resolve(here, path) {
  if (path[0] === 'crate') return path.slice(1)
  let base = here
  let rest = path
  if (rest[0] === 'self') rest = rest.slice(1)
  while (rest[0] === 'super') {
    base = base.slice(0, -1)
    rest = rest.slice(1)
  }
  return [...base, ...rest]
}

const publicUse = /\bpub\s+use\b([^;]+);/gu

/** Whether an item `name`, public in the module at `path`, can be named through the crate root, for `modules`. */
export function rustReach(modules) {
  const known = new Set(modules.map(module => module.path.join('::')))
  const visible = new Set([''])
  const named = new Set()
  let grew = true
  const add = (set, key) => {
    if (set.has(key)) return
    set.add(key)
    grew = true
  }
  while (grew) {
    grew = false
    for (const module of modules) {
      const key = module.path.join('::')
      if (module.public && visible.has(module.path.slice(0, -1).join('::'))) add(visible, key)
      if (!visible.has(key)) continue
      for (const [, tree] of module.masked.matchAll(publicUse)) {
        for (const {path} of rustUseTree(tree)) {
          const target = resolve(module.path, path).join('::')
          add(known.has(target) ? visible : named, target)
        }
      }
    }
  }
  return (path, name) => visible.has(path.join('::')) || named.has([...path, name].join('::'))
}
