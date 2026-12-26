// Checks the .NET extractor SDK's NuGet packages as a release attaches them: packs them (or takes the packages in the
// directory --packages names, such as the release's), then
//
// 1. every library in the solution that isn't a test project packs; every package is the release version
//    (Directory.Build.props), names the commit packed, holds exactly the files packages.json lists and has the nuspec
//    it records, and a package that carries the prebuilt .NET helper carries the published helper's files, byte for
//    byte;
// 2. (unless --contents) a project outside this repository installs them from a local folder source, publishes, and runs
//    an extractor that loads every package's library with the helper beside it.
//
//   node packages/extractors/sdk-dotnet/scripts/check-pack.mjs [--contents] [--update] [--keep] [--packages DIR]
//
// Publish the helper first (node packages/extractors/dotnet-support/scripts/publish.mjs). --update rewrites
// packages.json from what was packed, for a change to a package's contents or metadata that is meant.
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {parseArgs} from 'node:util'
import {
  contentProblems,
  describe,
  expectedFile,
  pack,
  packagesIn,
  proveInstall,
  readPackage,
  releaseVersion,
  unpackedLibraries,
} from './packages.mjs'

/** Packs into a scratch directory, or reads the given one, then runs the checks; returns the problems found. */
export function checkPack({contents = false, update = false, keep = false, packages: given} = {}) {
  const unpacked = unpackedLibraries()
  if (unpacked.length) return unpacked
  const scratch = given ? undefined : mkdtempSync(path.join(tmpdir(), 'projections-nuget-pack-'))
  try {
    const directory = given ?? path.join(scratch ?? '', 'packages')
    const files = given ? packagesIn(given) : pack(directory)
    if (!files.length) return [`No .nupkg in ${directory}`]
    const version = releaseVersion()
    const packages = files.map(readPackage)
    for (const found of packages) console.log(`${path.basename(found.file)}: ${found.files.size} files`)
    if (update) {
      const expected = Object.fromEntries(packages.map(found => [found.id, describe(found, version)]))
      writeFileSync(expectedFile, `${JSON.stringify(expected, null, 2)}\n`)
      console.log(`Wrote ${path.relative(process.cwd(), expectedFile)}`)
    }
    const problems = contentProblems(packages, JSON.parse(readFileSync(expectedFile, 'utf8')), version)
    if (problems.length || contents) return problems
    console.log(`\nInstalling ${packages.length} packages from a local folder source`)
    return proveInstall(directory, packages, version, {keep})
  } finally {
    if (scratch && !keep) rmSync(scratch, {recursive: true, force: true})
  }
}

if (import.meta.main) {
  const {values} = parseArgs({
    options: {
      contents: {type: 'boolean', default: false},
      update: {type: 'boolean', default: false},
      keep: {type: 'boolean', default: false},
      packages: {type: 'string'},
    },
  })
  try {
    const problems = checkPack(values)
    for (const problem of problems) console.error(`✗ ${problem}`)
    const installed = values.contents ? '' : ', and they install from a local folder'
    if (problems.length) process.exitCode = 1
    else console.log(`\nThe .NET packages are as packages.json records them${installed}.`)
  } catch (error) {
    console.error(error.message)
    process.exitCode = 1
  }
}
