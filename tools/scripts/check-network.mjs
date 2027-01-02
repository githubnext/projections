// Rule `network/gated`: every network access the CLI starts goes through its network gate
// (packages/cli/src/network.rs; docs/design/proposals/network.md, .decisions/0214-network-never-a-surprise.md). The gate's
// helpers are the only code that may name the GitHub CLI or Git's fetch, so this flags the string literals "gh" and
// "fetch" anywhere else in the CLI's Rust sources, tests aside. The process runner refuses such a command without the
// gate's permit when it runs; this fails review before it does. A Rust source isn't something ESLint reads, which is why
// this is a script of its own rather than an ESLint rule.
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'

export const rule = 'network/gated'

/** Rule `network/marked-tests`: the Rust tests that need the network, which the offline CI job leaves out. */
export const markedRule = 'network/marked-tests'

/**
 * How many Rust tests say they need the network: the offline CI job runs every other with only loopback
 * (docs/runner/network.md#checking-it-in-ci). Recorded debt only steps down (AGENTS.md):
 * marking another test raises this in the same change, which review sees, and a test that no longer needs it lowers it.
 */
export const networkTests = 0

/**
 * The markers a Rust test that needs the network carries: `#[ignore = "network"]` when it runs only on request, or a
 * check of `PROJECTIONS_TEST_WITHOUT_NETWORK` (which the offline job sets) when the other jobs still run it.
 */
const marker = /#\[ignore\s*=\s*"network"\]|"PROJECTIONS_TEST_WITHOUT_NETWORK"/gu

/** How many tests `text` marks as needing the network. */
export function marked(text) {
  return [...text.matchAll(marker)].length
}

export const advice =
  'Start gh or a Git fetch only through the network gate (packages/cli/src/network.rs: network::allow, then network::gh, network::git_fetch or network::fetch_into), so the access is named, said and refused under --offline'

/** The literals only the gate may write. */
const gated = /"(?:gh|fetch)"/gu

/** Whether `path` (relative to the root, '/'-separated) is CLI source the rule reads: the gate and tests aside. */
export function read(path) {
  if (!path.startsWith('packages/cli/src/') || !path.endsWith('.rs')) return false
  if (path === 'packages/cli/src/network.rs' || path.startsWith('packages/cli/src/network/')) return false
  return !/(?:^|\/)(?:tests|test_support)\.rs$/u.test(path) && !/\/tests\//u.test(path)
}

/**
 * `text`'s characters with Rust's strings, character literals and comments each replaced by spaces (newlines kept), so
 * braces in them don't count as code's.
 */
export function codeOnly(text) {
  // In UTF-16 code units, as the indexes below are: a character outside the Basic Multilingual Plane is two.
  const out = text.split('')
  const blank = (from, to) => {
    for (let index = from; index < to; index++) if (out[index] !== '\n') out[index] = ' '
  }
  let index = 0
  while (index < text.length) {
    const rest = text.slice(index)
    const raw = /^b?r(#*)"/u.exec(rest)
    if (rest.startsWith('//')) {
      const end = text.indexOf('\n', index)
      blank(index, end === -1 ? text.length : end)
      index = end === -1 ? text.length : end
    } else if (rest.startsWith('/*')) {
      let depth = 0
      let end = index
      while (end < text.length) {
        if (text.startsWith('/*', end)) {
          depth++
          end += 2
        } else if (text.startsWith('*/', end)) {
          depth--
          end += 2
          if (depth === 0) break
        } else end++
      }
      blank(index, end)
      index = end
    } else if (raw && !/\w/u.test(text[index - 1] ?? '')) {
      const close = `"${raw[1]}`
      const end = text.indexOf(close, index + raw[0].length)
      const stop = end === -1 ? text.length : end + close.length
      blank(index + raw[0].length, stop - close.length)
      index = stop
    } else if (text[index] === '"') {
      let end = index + 1
      while (end < text.length && text[end] !== '"') end += text[end] === '\\' ? 2 : 1
      blank(index + 1, end)
      index = end + 1
    } else if (text[index] === "'") {
      // A character literal ('{', '\n', '\u{7b}'); otherwise a lifetime ('a), which is code.
      const literal = /^'(?:\\(?:u\{[0-9a-fA-F]{1,6}\}|x[0-9a-fA-F]{2}|.)|[^\\'\n])'/u.exec(rest)
      if (literal) blank(index + 1, index + literal[0].length - 1)
      index += literal ? literal[0].length : 1
    } else index++
  }
  return out.join('')
}

/** `text` with its `#[cfg(test)]` modules blanked, line for line, so findings keep their line numbers. */
export function withoutTests(text) {
  const lines = text.split('\n')
  const code = codeOnly(text).split('\n')
  for (let index = 0; index < lines.length; index++) {
    if (code[index].trim() !== '#[cfg(test)]') continue
    let start = index + 1
    while (start < lines.length && code[start].trim().startsWith('#[')) start++
    if (!/^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{/u.test(code[start] ?? '')) continue
    let depth = 0
    let end = start
    for (; end < lines.length; end++) {
      for (const character of code[end]) {
        if (character === '{') depth++
        else if (character === '}') depth--
      }
      if (depth === 0) break
    }
    for (let blank = index; blank <= Math.min(end, lines.length - 1); blank++) lines[blank] = ''
    index = end
  }
  return lines.join('\n')
}

/** The 1-based lines in `text` that write a literal only the gate may. */
export function findings(text) {
  const kept = withoutTests(text)
  return [...kept.matchAll(gated)].map(match => kept.slice(0, match.index).split('\n').length)
}

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  const paths = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard', 'packages/cli/src'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
    .split('\0')
    .filter(path => path && read(path))
  const problems = []
  for (const path of paths) {
    let text
    try {
      text = readFileSync(join(root, path), 'utf8')
    } catch (error) {
      // A tracked file deleted in the working tree.
      if (error.code !== 'ENOENT') throw error
      continue
    }
    for (const line of findings(text)) problems.push(`${path}:${line}: ${rule}: ${advice}`)
  }
  // Every crate's, the examples' among them: the offline job runs the whole workspace.
  const rust = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', '*.rs'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
    .split('\0')
    .filter(path => path.endsWith('.rs'))
  let count = 0
  for (const path of rust) {
    try {
      count += marked(readFileSync(join(root, path), 'utf8'))
    } catch (error) {
      if (error.code !== 'ENOENT') throw error
    }
  }
  if (count !== networkTests) {
    problems.push(
      `${markedRule}: ${count} Rust tests are marked as needing the network (#[ignore = "network"] or PROJECTIONS_TEST_WITHOUT_NETWORK), and tools/scripts/check-network.mjs records ${networkTests}: change networkTests to ${count} in the same change, so review sees it`,
    )
  }
  if (problems.length) throw new Error(`Network access outside the gate:\n${problems.join('\n')}`)
  console.log(`Network: no access outside the gate in ${paths.length} CLI sources, and ${count} Rust tests marked as needing it`)
}
