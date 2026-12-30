// The manifest as published, for each npm package a release attaches (NPM_PACKAGES). The internal workspaces a
// package bundles are its devDependencies (so they build first, and only for that), and nothing published may name
// them. `npm publish` uploads package.json twice, in the tarball and as the version's registry metadata, so it must
// already be the published manifest on disk when publish starts: the release workflow runs `strip` in its throwaway
// checkout first. check-pack.mjs packs with it the same way and puts the original back, as does release-asset.mjs for
// the tarballs each GitHub release attaches. `strip` also removes the README's front matter (its description, for this
// repository's tools), which npm would show as text.
//
//   node scripts/manifest.mjs strip [DIRECTORY...]    rewrite each package's package.json and README.md as published
//
// DIRECTORY is a package's directory from the repository root; without one, the SDK's.
import {readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'

/** The repository root. */
export const repositoryRoot = fileURLToPath(new URL('../../../', import.meta.url))

/**
 * The npm packages every release attaches as tarballs, each by its directory from the repository root, in the order
 * they publish: a package after those it depends on. The release proof packs, checks and attaches each, and npm
 * publishing, once configured, publishes each (docs/contracts/packages.md).
 */
export const NPM_PACKAGES = ['packages/sdk', 'packages/extractors/prisma-typescript']

/** The SDK's directory, the default package. */
const sdkDirectory = fileURLToPath(new URL('..', import.meta.url))

export const manifestPath = join(sdkDirectory, 'package.json')
export const readmePath = join(sdkDirectory, 'README.md')

/** The file name `npm pack` gives the package whose manifest is `manifest`: `@scope/name` 1.2.3 is `scope-name-1.2.3.tgz`. */
export function tarballName(manifest) {
  return `${manifest.name.replace(/^@/u, '').replace('/', '-')}-${manifest.version}.tgz`
}

/**
 * `npm pack`s the package in `directory` (the SDK's by default) as published into `destination`, then puts the
 * manifest and README back. `npm(args, cwd)` runs npm and returns its standard output. Returns `npm pack --json`'s
 * entry for the tarball.
 */
export function packPublished(destination, npm, directory = sdkDirectory) {
  const manifest = join(directory, 'package.json')
  const readme = join(directory, 'README.md')
  const original = readFileSync(manifest, 'utf8')
  const originalReadme = readFileSync(readme, 'utf8')
  try {
    writeFileSync(manifest, published(original))
    writeFileSync(readme, publishedReadme(originalReadme))
    const [packed] = JSON.parse(npm(['pack', '--json', '--pack-destination', destination], directory))
    return packed
  } finally {
    writeFileSync(manifest, original)
    writeFileSync(readme, originalReadme)
  }
}

/** The published manifest for the manifest text `text`. */
export function published(text) {
  const manifest = JSON.parse(text)
  delete manifest.devDependencies
  return `${JSON.stringify(manifest, null, 2)}\n`
}

/** The published README for the README text `text`: without front matter. */
export function publishedReadme(text) {
  return text.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n+/u, '')
}

/** Rewrites the package in `directory` as published. */
function strip(directory) {
  const manifest = join(directory, 'package.json')
  const readme = join(directory, 'README.md')
  writeFileSync(manifest, published(readFileSync(manifest, 'utf8')))
  writeFileSync(readme, publishedReadme(readFileSync(readme, 'utf8')))
}

// Run as a script, not imported.
if (import.meta.main) {
  const [action, ...directories] = process.argv.slice(2)
  if (action !== 'strip') throw new Error('Expected strip')
  for (const directory of directories.length ? directories : ['packages/sdk']) {
    if (!NPM_PACKAGES.includes(directory)) {
      throw new Error(`${directory} is not one of the npm packages a release attaches: ${NPM_PACKAGES.join(', ')}`)
    }
    strip(join(repositoryRoot, directory))
  }
}
