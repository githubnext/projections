// The conformance check (conformance.mjs) for a Rust test: the composition through the library crate (a path from the
// crate, an alias of it or a module `use`d from it, or the item itself `use`d), in a #[test] function that isn't
// #[ignore]d, or a function of the file one calls. A function that binds one of those names to something else itself
// (a nested `fn`, a `let`, a parameter, or a `use` from another crate) gets no credit for it.
import {bare, escape, functionAt, reachable} from './bodies.mjs'
import {rustSource} from './rust.mjs'

/** The leaves of a `use` tree: each name (or `*`) a comma, a brace or the end follows, as `[leaf, alias]`. */
const leaves = tree => [...tree.trim().matchAll(/(?<!\w)(\w+|\*)(?:\s+as\s+(\w+))?\s*(?=[,}]|$)/gu)].map(([, leaf, alias]) => [leaf, alias])

/** Each `use` in `code`: the first segment of its path, and its leaves. */
const uses = code =>
  [...code.matchAll(/\buse\s+(?:::)?(\w+)(\W[^;]*)?;/gu)].map(([, root, rest = '']) => ({root, leaves: leaves(`${root}${rest}`)}))

/** Whether a function binds `name` itself, other than by a `use` from one of the crates `roots` names. */
const shadowsBy = roots => (text, name) => {
  const at = escape(name)
  const declared = [
    new RegExp(`\\bfn\\s+${at}(?!\\w)`, 'u'),
    new RegExp(`\\blet\\s+(?:mut\\s+)?${at}(?!\\w)`, 'u'),
    new RegExp(`[(,]\\s*(?:mut\\s+)?${at}\\s*:`, 'u'),
  ].some(pattern => pattern.test(text))
  const body = text.slice(Math.max(text.indexOf('{'), 0))
  return declared || uses(body).some(item => !roots.includes(item.root) && item.leaves.some(([leaf, alias]) => (alias ?? leaf) === name))
}

/** How `code` names the crate's items: `qualifiers` a path to one starts with, `locals` the composition's own names. */
function crateNames(code, crate, name) {
  const qualifiers = [crate]
  const locals = []
  for (const item of uses(code).filter(found => found.root === crate)) {
    for (const [leaf, alias] of item.leaves) {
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
  const crates = libraries
    .map(library => (/^name\s*=\s*"([^"]+)"/mu.exec(repo.read(`${library}/Cargo.toml`) ?? '')?.[1] ?? '').replaceAll('-', '_'))
    .filter(Boolean)
  const shadows = shadowsBy(crates)
  const found = [...code.matchAll(/((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)/gu)]
  const functions = found.map(match => ({
    ...functionAt(code, match, match[2], match.index + match[0].length),
    test: /#\[(?:\w+::)*test\]/u.test(match[1]) && !/#\[ignore\b/u.test(match[1]),
  }))
  const tests = functions.filter(item => item.test)
  const live = reachable(functions, tests, shadows)
  const used = crates.some(crate => {
    const {qualifiers, locals} = crateNames(code, crate, name)
    const path = qualifier => new RegExp(`(?<![:\\w])${qualifier}(?:\\s*::\\s*\\w+)*\\s*::\\s*${escape(name)}(?!\\w)`, 'u')
    return live.some(({body, text}) =>
      [...qualifiers.map(qualifier => [qualifier, path(qualifier)]), ...locals.map(local => [local, bare(local)])].some(
        ([binding, pattern]) => pattern.test(body) && !shadows(text, binding),
      ),
    )
  })
  return {test: tests.length > 0, uses: used}
}
