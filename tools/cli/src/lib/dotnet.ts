// .NET in the repository's tools: the solutions in the package map (each directory under packages/ with a `.slnx`
// solution that isn't inside a workspace, a crate or another solution's directory, so the prebuilt helper inside
// dotnet-support and the extractors' test fixtures aren't units of their own), the .NET SDK each pins, and the `dotnet`
// gate.
import {existsSync, readdirSync} from 'node:fs'
import {join} from 'node:path'
import {isString, optional, shape} from './guards.ts'
import type {GateContext, Plan} from './gates.ts'
import type {Unit} from './packages.ts'
import {git, probe, readJson} from './repo.ts'

/** A solution file's extension: the one file a .NET unit's tools are pointed at. */
const solutionExtension = '.slnx'

/** Directories of the .NET solutions under packages/ that Git tracks or would add, outside `inside`. */
export function dotnetSolutions(root: string, inside: readonly string[]): string[] {
  const listed = git(root, [
    '-c',
    'core.fsmonitor=false',
    'ls-files',
    '--cached',
    '--others',
    '--exclude-standard',
    '--',
    'packages/**/*.slnx',
  ])
  const directories = (listed ?? '')
    .split('\n')
    .filter(path => path.endsWith(solutionExtension) && existsSync(join(root, path)))
    .map(path => path.slice(0, path.lastIndexOf('/')))
  const within = (path: string, parents: readonly string[]) => parents.some(parent => path.startsWith(`${parent}/`))
  return [...new Set(directories)].filter(path => !within(path, inside) && !within(path, directories)).toSorted()
}

/** The solution file in a .NET unit's directory (its name, relative to it), which must be exactly one. */
export function solutionIn(root: string, directory: string): string {
  const found = readdirSync(join(root, directory)).filter(name => name.endsWith(solutionExtension))
  const [only] = found
  if (found.length !== 1 || only === undefined) {
    throw new Error(`${directory} must hold exactly one .slnx solution, not ${found.length}`)
  }
  return only
}

/** A solution's name, which `tools test` also takes: its file name without `.slnx`. */
export const solutionName = (file: string): string => file.slice(0, -solutionExtension.length)

/** The fields of a global.json that pin the .NET SDK. */
const isGlobalJson = shape({sdk: optional(shape({version: optional(isString)}))})

/**
 * The .NET SDK a unit's global.json pins (its `version`, and `wanted`, as a sentence names it), and the version `dotnet` resolves in its
 * directory, which is undefined when it can't resolve the pinned one.
 */
export function dotnetSdk(root: string, directory: string): {version: string | undefined; wanted: string; installed: string | undefined} {
  const version = readJson(root, `${directory}/global.json`, isGlobalJson)?.sdk?.version
  return {
    version,
    wanted: version ? `the .NET SDK ${version} (${directory}/global.json)` : 'the .NET SDK',
    installed: probe(join(root, directory), ['dotnet', '--version']),
  }
}

/** The .NET solutions to check: every one, or those the change touches. */
const dotnetUnits = (context: GateContext) =>
  context.units.filter(unit => unit.kinds.includes('dotnet') && (!context.affected || context.affected.changed.includes(unit.path)))

/** Without the .NET SDK a unit's global.json pins: a problem in CI, a skip elsewhere; undefined when every one has it. */
function missingSdk(context: GateContext, units: readonly Unit[]): Plan | undefined {
  for (const unit of units) {
    const sdk = dotnetSdk(context.root, unit.path)
    if (sdk.installed) continue
    if (!process.env.CI) return {skip: `needs ${sdk.wanted} (https://dotnet.microsoft.com/download)`}
    return {internal: () => [{file: `${unit.path}/global.json`, line: undefined, message: `${sdk.wanted} is not installed`}]}
  }
  return undefined
}

/**
 * Each .NET solution built with its lock files enforced and warnings as errors (its Directory.Build.props), then held to
 * `dotnet format`, and each C# built-in entry's evaluated references held to its library and the SDK; without the .NET SDK its global.json pins, a problem in CI and a skip elsewhere.
 */
export function dotnetPlan(context: GateContext): Plan {
  const units = dotnetUnits(context)
  if (!units.length) return {skip: context.affected ? 'no .NET solution changed' : 'no .NET solution'}
  const missing = missingSdk(context, units)
  if (missing) return missing
  return {
    commands: [
      ...units.flatMap(unit => {
        const solution = solutionIn(context.root, unit.path)
        return [
          {argv: ['dotnet', 'build', solution, '-p:RestoreLockedMode=true', '--nologo'], cwd: unit.path},
          {argv: ['dotnet', 'format', solution, '--verify-no-changes', '--no-restore'], cwd: unit.path},
        ]
      }),
      // The references MSBuild evaluates for each C# built-in entry, which the built-ins check can't read from source.
      {argv: ['node', 'tools/scripts/check-built-ins/dotnet-references.mjs']},
    ],
  }
}

/** A .NET solution's check of the NuGet packages it packs, relative to its directory (docs/maintainers/nuget-publishing.md). */
const packCheck = 'scripts/check-pack.mjs'

/**
 * The NuGet packages each .NET solution with a pack check packs: the prebuilt .NET helper, which two of them carry, is
 * published, then they are packed, held to the contents and metadata the solution records, and installed from a local
 * folder source; without the .NET SDK its global.json pins, a problem in CI and a skip elsewhere.
 */
export function dotnetPackagesPlan(context: GateContext): Plan {
  const units = dotnetUnits(context).filter(unit => existsSync(join(context.root, unit.path, packCheck)))
  if (!units.length) return {skip: context.affected ? 'no packed .NET solution changed' : 'no packed .NET solution'}
  const missing = missingSdk(context, units)
  if (missing) return missing
  return {
    commands: [
      {argv: ['node', 'packages/extractors/dotnet-support/scripts/publish.mjs']},
      ...units.map(unit => ({argv: ['node', `${unit.path}/${packCheck}`]})),
    ],
  }
}
