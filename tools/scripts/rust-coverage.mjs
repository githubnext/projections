// The Rust coverage gates (.cargo/coverage.json; policy in packages/engine/TESTING.md). Each gate runs its packages'
// tests under cargo-llvm-cov on their own, so only its own tests count, prints the lines its thresholds' files leave
// uncovered, and holds each threshold's files, summed, to its line and region percentages.
//
//   node tools/scripts/rust-coverage.mjs [gate...] [--html]
//
// With gate names, only those run. --html also writes each gate's report to <target>/llvm-cov/<gate>/html.
import {spawnSync} from 'node:child_process'
import {mkdtempSync, readFileSync, rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join, posix, relative, sep} from 'node:path'
import {fileURLToPath} from 'node:url'

/** Whether a repository-relative path is under one of a threshold's globs. */
export function within(path, globs) {
  return globs.some(glob => posix.matchesGlob(path, glob))
}

/**
 * A threshold's files summed from cargo-llvm-cov's JSON summary (`files`, each with a repository-relative `path`):
 * its line and region counts and percentages, and whether it meets its gate. No file under it fails, since a gate
 * whose globs no longer match anything measures nothing.
 */
export function evaluate(threshold, files) {
  const matched = files.filter(file => within(file.path, threshold.paths))
  const sum = kind =>
    matched.reduce(
      (total, file) => ({count: total.count + file.summary[kind].count, covered: total.covered + file.summary[kind].covered}),
      {count: 0, covered: 0},
    )
  const percent = ({count, covered}) => (count ? (100 * covered) / count : 0)
  const lines = sum('lines')
  const regions = sum('regions')
  const result = {
    files: matched.map(file => file.path).toSorted(),
    lines: {...lines, percent: percent(lines)},
    regions: {...regions, percent: percent(regions)},
  }
  return {...result, passes: matched.length > 0 && result.lines.percent >= threshold.lines && result.regions.percent >= threshold.regions}
}

/** The lines an lcov report leaves uncovered, by repository-relative path. */
export function uncovered(lcov, toPath) {
  const missing = new Map()
  let file
  for (const line of lcov.split('\n')) {
    if (line.startsWith('SF:')) file = toPath(line.slice(3))
    else if (line.startsWith('DA:')) {
      const [number, hits] = line.slice(3).split(',').map(Number)
      if (hits === 0) missing.set(file, [...(missing.get(file) ?? []), number])
    }
  }
  return missing
}

/** Sorted line numbers as ranges: `3-5, 9`. */
export function ranges(numbers) {
  const parts = []
  for (const number of numbers.toSorted((a, b) => a - b)) {
    const last = parts.at(-1)
    if (last && number === last[1] + 1) last[1] = number
    else parts.push([number, number])
  }
  return parts.map(([first, last]) => (first === last ? `${first}` : `${first}-${last}`)).join(', ')
}

const format = ({covered, count, percent}) => `${percent.toFixed(2)}% (${covered}/${count})`

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  const config = JSON.parse(readFileSync(join(root, '.cargo/coverage.json'), 'utf8'))
  const args = process.argv.slice(2)
  const html = args.includes('--html')
  const names = args.filter(arg => arg !== '--html')
  const unknown = names.filter(name => !config.gates.some(gate => gate.name === name))
  if (unknown.length) {
    console.error(`Unknown coverage gate ${unknown.join(', ')}: .cargo/coverage.json has ${config.gates.map(gate => gate.name).join(', ')}`)
    process.exit(2)
  }
  const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target')
  const scratch = mkdtempSync(join(tmpdir(), 'projections-rust-coverage-'))
  const cargo = cargoArgs => {
    const result = spawnSync('cargo', ['llvm-cov', ...cargoArgs], {cwd: root, stdio: 'inherit'})
    if (result.status !== 0) {
      rmSync(scratch, {recursive: true, force: true})
      process.exit(result.status ?? 1)
    }
  }
  const toPath = file => relative(root, file).split(sep).join('/')
  let failed = false
  try {
    for (const gate of config.gates.filter(candidate => !names.length || names.includes(candidate.name))) {
      console.log(`\nCoverage gate ${gate.name}: ${gate.description}`)
      // The workspace's instrumented binaries too, not just the profiles: the report reads every binary in the target
      // directory, and one left from other sources (a rebase, another gate) reports their lines as uncovered.
      cargo(['clean', '--workspace'])
      cargo(['--no-report', '--locked', ...gate.packages.flatMap(name => ['-p', name]), ...gate.args])
      const json = join(scratch, `${gate.name}.json`)
      const lcov = join(scratch, `${gate.name}.lcov`)
      cargo(['report', '--json', '--summary-only', '--output-path', json])
      cargo(['report', '--lcov', '--output-path', lcov])
      if (html) cargo(['report', '--html', '--output-dir', join(target, 'llvm-cov', gate.name)])
      const files = JSON.parse(readFileSync(json, 'utf8')).data.flatMap(data =>
        data.files.map(file => ({...file, path: toPath(file.filename)})),
      )
      const missing = uncovered(readFileSync(lcov, 'utf8'), toPath)
      for (const threshold of gate.thresholds) {
        const result = evaluate(threshold, files)
        for (const path of result.files.filter(name => missing.has(name))) console.log(`  ${path}: ${ranges(missing.get(path))}`)
        console.log(
          `${result.passes ? '✓' : '✗'} ${threshold.paths.join(', ')}: lines ${format(result.lines)}, at least ${threshold.lines}%; regions ${format(result.regions)}, at least ${threshold.regions}%${result.files.length ? '' : ' (no file matched)'}`,
        )
        failed ||= !result.passes
      }
    }
  } finally {
    rmSync(scratch, {recursive: true, force: true})
  }
  if (failed) {
    console.error(
      '\nA coverage gate failed: add behavioral tests (packages/engine/TESTING.md), or lower a threshold in .cargo/coverage.json only with a reason.',
    )
    process.exit(1)
  }
}
