// The check of the references MSBuild evaluates for each C# entry project of a built-in (`.built-ins/`), which the .NET
// gate runs (tools/cli/src/lib/dotnet.ts) where the .NET SDK is: the built-ins check reads project files alone, and
// Directory.Build.props, targets and imports can add references and sources they don't show. An entry project may
// reference only its libraries and the SDK's core, no package but those the .NET SDK adds implicitly and no assembly
// directly, and compile only its declared entry files.
import {spawnSync} from 'node:child_process'
import {dirname, join, relative} from 'node:path'
import {fileURLToPath} from 'node:url'
import {diskRepository} from '../check-built-ins.mjs'
import {projectOf} from './csharp.mjs'
import {dotnetSdk, dotnetSdkNamespace, languages, registryFile} from './names.mjs'
import {registryFromFiles, registryPaths} from './registry.mjs'

/**
 * The problems with the references and sources MSBuild evaluates for `project` (a path), given what it may reference
 * and its declared entry files (repository paths).
 */
export function referenceProblems(root, project, allowed, evaluate, entries = []) {
  const items = evaluate(join(root, project))
  const problems = []
  for (const reference of items.ProjectReference ?? []) {
    const target = relative(root, dirname(reference.FullPath)).replaceAll('\\', '/')
    if (!allowed.has(target)) {
      problems.push(`${project} references ${target} once MSBuild evaluates it, which is neither its library nor the SDK`)
    }
  }
  for (const reference of items.PackageReference ?? []) {
    if (reference.IsImplicitlyDefined === 'true') continue
    problems.push(`${project} references the package ${reference.Identity} once MSBuild evaluates it: an entry composes its library alone`)
  }
  for (const reference of items.Reference ?? []) {
    if (reference.IsImplicitlyDefined === 'true') continue
    problems.push(
      `${project} references the assembly ${reference.Identity} directly once MSBuild evaluates it: an entry composes its library alone`,
    )
  }
  const declared = new Set(entries)
  for (const source of items.Compile ?? []) {
    const path = relative(root, source.FullPath).replaceAll('\\', '/')
    if (!declared.has(path)) {
      problems.push(`${project} compiles ${path} once MSBuild evaluates it, which isn't its entry: private code of the entry`)
    }
  }
  return problems
}

/** The items MSBuild evaluates for a project, with the repository's own `dotnet`. */
function evaluated(path) {
  const items = ['ProjectReference', 'PackageReference', 'Reference', 'Compile'].map(item => `-getItem:${item}`)
  const result = spawnSync('dotnet', ['msbuild', path, ...items, '-nologo'], {
    encoding: 'utf8',
  })
  if (result.status !== 0) throw new Error(`dotnet msbuild ${path} failed: ${(result.stdout + result.stderr).trim()}`)
  return JSON.parse(result.stdout).Items ?? {}
}

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../../', import.meta.url))
  const repo = diskRepository(root)
  const paths = registryPaths((repo.list(`${registryFile}/extractors`) ?? []).map(name => `${registryFile}/extractors/${name}`))
  const {registry} = registryFromFiles(paths.map(path => [path, repo.read(path)]))
  const problems = []
  for (const declaration of Object.values(registry.parts)) {
    const allowed = new Set([...[declaration.library].flat(), `${dotnetSdk}/${dotnetSdkNamespace}`])
    const entries = [declaration.entry].flat()
    for (const file of entries.filter(path => path.endsWith(languages.csharp))) {
      const project = projectOf(repo, file)
      if (!project) problems.push(`${file} is in no C# project`)
      else problems.push(...referenceProblems(root, project.path, allowed, evaluated, entries))
    }
  }
  for (const problem of problems) console.error(problem)
  process.exitCode = problems.length ? 1 : 0
}
