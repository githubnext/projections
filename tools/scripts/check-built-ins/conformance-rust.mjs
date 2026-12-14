// The conformance check (conformance.mjs) for a Rust test: the composition through the library crate (a path from the
// crate, an alias of it or a module `use`d from it, or the item itself `use`d), in a #[test] function that isn't
// #[ignore]d, or a function of the file one calls.
import {bare, escape, functionAt, reachable} from './bodies.mjs'
import {rustSource} from './rust.mjs'

/** Whether a function declares `name` itself (a nested `fn`, a `let` or a parameter), shadowing an import. */
function shadows(text, name) {
  const at = escape(name)
  return [
    new RegExp(`\\bfn\\s+${at}(?!\\w)`, 'u'),
    new RegExp(`\\blet\\s+(?:mut\\s+)?${at}(?!\\w)`, 'u'),
    new RegExp(`[(,]\\s*(?:mut\\s+)?${at}\\s*:`, 'u'),
  ].some(pattern => pattern.test(text))
}

/** How `code` names the crate's items: `qualifiers` a path to one starts with, `locals` the composition's own names. */
function crateNames(code, crate, name) {
  const qualifiers = [crate]
  const locals = []
  for (const [, alias] of code.matchAll(new RegExp(`\\buse\\s+(?:::)?${crate}\\s+as\\s+(\\w+)\\s*;`, 'gu'))) qualifiers.push(alias)
  for (const [, items] of code.matchAll(new RegExp(`\\buse\\s+(?:::)?${crate}\\s*::([^;]*);`, 'gu'))) {
    // The leaves of the `use` tree: a name (or `*`) a comma, a brace or the end follows, perhaps renamed.
    for (const [, leaf, alias] of items.trim().matchAll(/(?<!\w)(\w+|\*)(?:\s+as\s+(\w+))?\s*(?=[,}]|$)/gu)) {
      if (leaf === name || leaf === '*') locals.push(alias ?? name)
      else if (leaf !== 'self') qualifiers.push(alias ?? leaf)
    }
  }
  return {qualifiers, locals}
}

/** Whether a #[test] function, or a function of the file one calls, uses the composition through the library crate. */
export function rustUses(repo, source, libraries, composition) {
  const code = rustSource(source)
  const name = composition.replace(/\(\)$/u, '').split('::').at(-1)
  const found = [...code.matchAll(/((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)/gu)]
  const functions = found.map(match => ({
    ...functionAt(code, match, match[2], match.index + match[0].length),
    test: /#\[(?:\w+::)*test\]/u.test(match[1]) && !/#\[ignore\b/u.test(match[1]),
  }))
  const tests = functions.filter(item => item.test)
  const live = reachable(functions, tests)
  const uses = libraries.some(library => {
    const crate = (/^name\s*=\s*"([^"]+)"/mu.exec(repo.read(`${library}/Cargo.toml`) ?? '')?.[1] ?? '').replaceAll('-', '_')
    if (!crate) return false
    const {qualifiers, locals} = crateNames(code, crate, name)
    const path = new RegExp(`(?<![:\\w])(?:${qualifiers.join('|')})(?:\\s*::\\s*\\w+)*\\s*::\\s*${escape(name)}(?!\\w)`, 'u')
    return live.some(({body, text}) => path.test(body) || locals.some(local => bare(local).test(body) && !shadows(text, local)))
  })
  return {test: tests.length > 0, uses}
}
