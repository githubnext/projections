// What the installed CLI can do, as `projections --version --json` lists it (decision 0234): the Action asks before it
// passes an option a CLI from before it would refuse, rather than trying it and reading the words it's refused in.
// No dependencies.
import {spawnSync} from 'node:child_process'
import {compareTags} from './release.mjs'

/**
 * The release each capability came in, for a CLI from before `--version --json`, which lists none: it has those its
 * release had. A capability newer than that document (`locale`, `notes-file`, `not-comparable`, `init-json`) isn't
 * here, so such a CLI never has it.
 */
export const capabilitySince = Object.freeze({
  apng: 'v0.7.0',
  'apng-color-modes': 'v0.12.0',
  'color-mode': 'v0.15.0',
  'color-modes': 'v0.7.0',
  'image-themes': 'v0.15.0',
  'max-width': 'v0.7.0',
  'pr-artifact-art': 'v0.10.0',
  'renderer-bundle': 'v0.11.0',
})

/**
 * The capabilities a `projections.version` document lists, from what `projections --version --json` printed, or
 * undefined when it printed none (a CLI from before it prints only its version).
 * @param {string | undefined} printed
 * @returns {string[] | undefined}
 */
export function listedCapabilities(printed) {
  let document
  try {
    document = JSON.parse(printed ?? '')
  } catch {
    return undefined
  }
  const listed = document?.format === 'projections.version' ? document.capabilities : undefined
  return Array.isArray(listed) && listed.every(item => typeof item === 'string') ? listed : undefined
}

/**
 * The capabilities of a CLI from before `--version --json`, from the version its `--version` printed
 * (`projections 0.14.0`): each of `capabilitySince` its release has. A development build (`0.14.1-dev.<commit>`) is
 * ordered as a prerelease of its next release, so it has those of the releases before that one; a newer one lists its
 * own. A version it can't read has none.
 * @param {string | undefined} printed
 * @returns {string[]}
 */
export function capabilitiesOfVersion(printed) {
  const [version] = /\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?/u.exec(printed ?? '') ?? []
  if (!version) return []
  return Object.keys(capabilitySince).filter(capability => compareTags(`v${version}`, capabilitySince[capability]) >= 0)
}

/** What each CLI, by its path, can do, asked once a run. */
const asked = new Map()

/**
 * What the CLI at `cli` can do: the capabilities its `--version --json` lists or, for a CLI from before that, those of
 * its version (`capabilitiesOfVersion`). Asked once for each CLI.
 * @param {string} cli
 * @param {typeof spawnSync} [run]
 * @returns {ReadonlySet<string>}
 */
export function cliCapabilities(cli, run = spawnSync) {
  const known = asked.get(cli)
  if (known) return known
  const listed = listedCapabilities(run(cli, ['--version', '--json'], {encoding: 'utf8'}).stdout)
  const capabilities = new Set(listed ?? capabilitiesOfVersion(run(cli, ['--version'], {encoding: 'utf8'}).stdout))
  asked.set(cli, capabilities)
  return capabilities
}
