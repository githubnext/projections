// Fails when a crate turns on a serde_json feature that changes how JSON numbers or objects behave. Cargo unifies a
// crate's features across everything built with it, so one dependency that enables `arbitrary_precision` changes how
// the native Engine parses, compares and prints numbers, while the Wasm Engine, built without that dependency, keeps
// the default: their canonical forms and digests would differ, against decision 0004 (one Engine). The Engine's
// conformance suite doesn't see it, because it builds without the crates that turn the feature on.
//
//   node tools/scripts/serde-json-features.mjs    check every workspace crate, on every target, dev-dependencies too
import {execFileSync} from 'node:child_process'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../../', import.meta.url))

/** The serde_json features no crate in the workspace's builds may turn on, and why. */
export const FORBIDDEN = {
  arbitrary_precision:
    'serde_json::Number keeps its text, so the native Engine parses, compares and canonicalizes numbers differently from the Wasm Engine (decision 0004)',
}

/** Whether `line` of `cargo tree` is a feature node of serde_json, and which feature: `├── serde_json feature "x"`. */
const featureNode = /^[│├└─ ]*serde_json feature "(?<feature>[^"]+)"$/u

/** The crate a `cargo tree` line names, without the tree's drawing: `starlark v0.14.3`. */
const crate = line => line.replace(/^[│├└─ ]*/u, '').replace(/ \(.*\)$/u, '')

/**
 * The forbidden features `tree`, the output of `cargo tree -e features -i serde_json`, shows turned on, each with what
 * turns it on: the line beneath its node.
 */
export function forbiddenFeatures(tree, forbidden = FORBIDDEN) {
  const lines = tree.split('\n')
  const found = []
  lines.forEach((line, at) => {
    const feature = featureNode.exec(line)?.groups?.feature
    if (feature === undefined || !Object.hasOwn(forbidden, feature)) return
    const below = lines[at + 1]
    found.push({feature, enabledBy: below === undefined ? 'unknown' : crate(below), reason: forbidden[feature]})
  })
  return found
}

if (import.meta.main) {
  const tree = execFileSync(
    'cargo',
    ['tree', '--quiet', '--locked', '--workspace', '--target', 'all', '--edges', 'features', '--invert', 'serde_json'],
    {cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024},
  )
  const found = forbiddenFeatures(tree)
  for (const {feature, enabledBy, reason} of found) {
    console.error(`serde_json feature "${feature}" is on, turned on by ${enabledBy}: ${reason}.`)
  }
  if (found.length) {
    console.error('Drop the dependency, or use a version or the features of it that leave the feature off.')
    process.exit(1)
  }
  console.log(`serde_json: none of ${Object.keys(FORBIDDEN).join(', ')} is on`)
}
