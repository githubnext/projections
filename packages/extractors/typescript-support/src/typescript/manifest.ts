import path from 'node:path'
import {endsWithAny, rules} from './rules.js'

// A package's public subpaths as its manifest declares them, and which export targets can be code. The Rust statement
// of these rules (`src/manifest`), which `projections explore` calls, runs the same cases (conformance/).

/** A package's public subpaths and their targets, from `exports`, or `types`/`typings`. */
export function mappings(manifest: Record<string, unknown>): [string, unknown][] {
  const exports = manifest.exports
  if (exports !== undefined) {
    return exports && typeof exports === 'object' && !Array.isArray(exports) && Object.keys(exports).some(key => key.startsWith('.'))
      ? Object.entries(exports)
      : [['.', exports]]
  }
  if (manifest.types !== undefined || manifest.typings !== undefined) return [['.', manifest.types ?? manifest.typings]]
  return []
}

/** Whether an export target can be code: a script or declaration file, or a path or pattern without an extension. */
const codeTarget = (target: string): boolean => !path.extname(target) || endsWithAny(target, rules.extensions.code)

/** A branch's targets that can be code, each once and sorted. A subpath that exports only data or styles has none. */
export const codeTargets = (targets: string[]): string[] => [...new Set(targets)].toSorted().filter(codeTarget)
