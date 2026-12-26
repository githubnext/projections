// Packs the .NET extractor SDK's NuGet packages for the release proof job, which attaches them to the GitHub release
// beside the CLI's executables, each with its own .sha256. Teams add them as a local folder source until NuGet.org
// publishing is approved (docs/maintainers/nuget-publishing.md).
//
//   node packages/extractors/sdk-dotnet/scripts/release-asset.mjs OUTPUT
//
// Publish the helper first (node packages/extractors/dotnet-support/scripts/publish.mjs). Packs into OUTPUT, checks the
// packages as check-pack.mjs does (contents, metadata, and an install from OUTPUT as a local folder source), then writes
// OUTPUT/<package>.nupkg.sha256 for each.
import {resolve} from 'node:path'
import {checkPack} from './check-pack.mjs'
import {pack, packagesIn, writeChecksums} from './packages.mjs'

const [output] = process.argv.slice(2)
if (!output) throw new Error('Usage: release-asset.mjs OUTPUT')
const destination = resolve(output)
pack(destination)
const problems = checkPack({packages: destination})
for (const problem of problems) console.error(`✗ ${problem}`)
if (problems.length) {
  process.exitCode = 1
} else {
  for (const {name, digest} of writeChecksums(packagesIn(destination))) console.log(`${name} (sha256 ${digest})`)
}
