// The checksum files dist writes beside a release's archives (`<archive>.sha256`) and for all of them (`sha256.sum`),
// rewritten as `sha256sum` writes them: `<hex>  <file>`, one line each, ending with one newline. cargo-dist 0.34.0
// marks each file binary (`<hex> *<file>`) and leaves a blank line after the last, which `shasum -a 256 --check` reports
// as an improperly formatted line. release-approval.yml rewrites each dist artifact's files and uploads them over it,
// before the approval attests them and announce attaches them. docs/maintainers/releasing.md#cutting-a-release.
//
//   node tools/scripts/release-checksums.mjs DIR
//       rewrites every *.sha256 and sha256.sum file directly in DIR, failing on a line that isn't a checksum
import {readFileSync, readdirSync, writeFileSync} from 'node:fs'
import {join, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'

/** A `sha256sum` line: the digest, then a space and the mode (` ` text, `*` binary), then the file. */
const line = /^(?<digest>[0-9a-f]{64}) [ *](?<file>.+)$/u

/** Whether `name` is a checksum file dist writes. */
export const isChecksumFile = name => name.endsWith('.sha256') || name === 'sha256.sum'

/** `text`, a checksum file, as `<hex>  <file>` lines, each ending with a newline, and no blank ones. */
export function normalizedChecksums(text) {
  const entries = text
    .split(/\r?\n/u)
    .filter(entry => entry.trim() !== '')
    .map(entry => {
      const match = line.exec(entry)
      if (!match) throw new Error(`Not a checksum line: ${JSON.stringify(entry)}`)
      return `${match.groups.digest}  ${match.groups.file}\n`
    })
  if (entries.length === 0) throw new Error('No checksums')
  return entries.join('')
}

/** Rewrites each checksum file directly in `directory`, returning the names of those that changed. */
export function normalizeDirectory(directory) {
  const changed = []
  for (const name of readdirSync(directory).filter(isChecksumFile).toSorted()) {
    const file = join(directory, name)
    const text = readFileSync(file, 'utf8')
    let normalized
    try {
      normalized = normalizedChecksums(text)
    } catch (error) {
      throw new Error(`${name}: ${error.message}`, {cause: error})
    }
    if (normalized !== text) {
      writeFileSync(file, normalized)
      changed.push(name)
    }
  }
  return changed
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [directory] = process.argv.slice(2)
  if (!directory) {
    console.error('Usage: node tools/scripts/release-checksums.mjs DIR')
    process.exit(2)
  }
  const changed = normalizeDirectory(directory)
  console.log(changed.length === 0 ? 'Every checksum file is already normalized.' : `Normalized ${changed.join(', ')}.`)
}
