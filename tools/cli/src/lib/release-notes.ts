// Whether a release's notes fit a GitHub release, checked before tagging (docs/maintainers/releasing.md#release-notes):
// GitHub rejects a release body over 125,000 characters, and dist's body is the version's CHANGELOG.md section with its
// install, download and attestation sections after it. `tools changelog <version>` and the release bump
// (`tools version <version>`) estimate it here; the release pull request's CI measures dist's own body
// (tools/scripts/release-notes.mjs check), and a release that is tagged anyway links its Fixes to CHANGELOG.md.
import {changelogFile, readFragments} from './changelog.ts'
import {assembleChangelog, notesVersion} from './changelog-notes.ts'
import type {Problem} from './problems.ts'
import {readText} from './repo.ts'

/** The most characters GitHub accepts in a release body, which tools/scripts/release-notes.mjs fits notes to. */
export const releaseBodyLimit = 125_000

/** Room left for what dist adds around the notes: its heading and install, download and attestation sections (3,081 characters for v0.3.5). */
export const distAllowance = 5_000

/** The text of `## v<version>`'s section in `changelog`, without its heading, and its heading's line (1-based). */
export function versionNotes(changelog: string, version: string): {notes: string; line: number} | undefined {
  const lines = changelog.split('\n')
  const start = lines.findIndex(line => line.trim() === `## v${version}`)
  if (start < 0) return undefined
  const end = lines.findIndex((line, index) => index > start && line.startsWith('## '))
  return {
    notes: lines
      .slice(start + 1, end < 0 ? undefined : end)
      .join('\n')
      .trim(),
    line: start + 1,
  }
}

/** The length of the `### Fixes` section in `notes`, or 0 without one. */
function fixesLength(notes: string): number {
  const lines = notes.split('\n')
  const start = lines.indexOf('### Fixes')
  if (start < 0) return 0
  const end = lines.findIndex((line, index) => index > start && /^#{1,3} /u.test(line))
  return lines.slice(start, end < 0 ? undefined : end).join('\n').length
}

/** A problem when `notes` would make `release`'s GitHub release body longer than GitHub allows. */
export function notesLengthProblems(notes: string, release: string, line?: number): Problem[] {
  const budget = releaseBodyLimit - distAllowance
  const over = notes.length - budget
  if (over <= 0) return []
  const format = (number: number) => number.toLocaleString('en-US')
  const fixes = fixesLength(notes)
  const advice =
    fixes >= over
      ? `moving its Fixes section (${format(fixes)} characters) to a link to CHANGELOG.md is enough`
      : fixes
        ? `its Fixes section is only ${format(fixes)} characters, so trim other sections too`
        : 'trim its sections'
  return [
    {
      file: changelogFile,
      line,
      message:
        `v${release}'s release notes are ${format(notes.length)} characters: with dist's install and download sections, its GitHub release body would pass the ${format(releaseBodyLimit)} characters GitHub allows. ` +
        `Shorten them by at least ${format(over)} characters before tagging: ${advice}. Tagged as they are, the release still publishes, with its Fixes section (or all its notes) replaced by a link to CHANGELOG.md.`,
    },
  ]
}

/** The notes `release` would have once the release bump assembles the fragments, and whether they fit. */
export function releaseNotesReport(root: string, release: string): {length: number; problems: Problem[]} {
  const changelog = readText(root, changelogFile) ?? ''
  const assembled = assembleChangelog(changelog, readFragments(root).fragments, release)
  const version = notesVersion(release)
  const section = versionNotes(assembled, version)
  if (!section) return {length: 0, problems: []}
  // The heading's line in CHANGELOG.md as it is, when the section is already there.
  const line = versionNotes(changelog, version)?.line
  return {length: section.notes.length, problems: notesLengthProblems(section.notes, release, line)}
}
