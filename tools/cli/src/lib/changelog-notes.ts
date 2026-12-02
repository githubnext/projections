// A release's notes from the changelog fragments (changelog.ts, changelog.d/README.md): the section they make, and the
// release step that writes it to CHANGELOG.md and deletes them.
import {rmSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {changelogFile, readFragments, sectionHeading, sections, type Fragment, type SectionKey} from './changelog.ts'
import {readText} from './repo.ts'

/** The line renderer authors upgrade by, at the top of their section. */
const upgradeLine = (version: string) =>
  `Upgrade \`@githubnext/projections\` to \`https://github.com/githubnext/projections/releases/download/v${version}/githubnext-projections-${version}.tgz\` together with the ${version} CLI.`

/** Each section's lines, in section order, fragment order within one. */
function grouped(fragments: readonly Fragment[]): Map<SectionKey, string[]> {
  const result = new Map<SectionKey, string[]>()
  for (const {key} of sections) {
    const lines = fragments.filter(fragment => fragment.section === key).flatMap(fragment => fragment.lines)
    if (lines.length) result.set(key, lines)
  }
  return result
}

/** A section's body: an intro's paragraphs apart, list items together, renderer authors led by the upgrade line. */
function sectionBody(key: SectionKey, lines: readonly string[], version: string | undefined): string {
  if (key === 'intro') return lines.join('\n\n')
  const items = lines.join('\n')
  return key === 'renderer-authors' && version ? `${upgradeLine(version)}\n\n${items}` : items
}

/**
 * The release notes the fragments make: `## v<version>` (`## Unreleased` without a version), the intro, then each
 * section with fragments under its `###` heading, in section order.
 */
export function renderSection(fragments: readonly Fragment[], version?: string): string {
  const parts = [version ? `## v${version}` : '## Unreleased']
  for (const [key, lines] of grouped(fragments)) {
    const heading = sectionHeading(key, version)
    if (heading) parts.push(`### ${heading}`)
    parts.push(sectionBody(key, lines, version))
  }
  return `${parts.join('\n\n')}\n`
}

/** The version a release's notes go under: a prerelease shares its base version's (docs/maintainers/releasing.md). */
export const notesVersion = (version: string) => version.replace(/-.*$/u, '')

/** `## v<version>` sections in CHANGELOG.md: the line each starts at and the line after it ends. */
function versionSections(lines: readonly string[]): {version: string; start: number; end: number}[] {
  const starts = lines.flatMap((line, index) => (line.startsWith('## ') ? [index] : []))
  return starts.map((start, position) => ({
    version: (lines[start] ?? '').slice(3).trim().replace(/^v/u, ''),
    start,
    end: starts[position + 1] ?? lines.length,
  }))
}

/** Adds `additions` to an existing release section (a prerelease's): each list at the end of its section, new sections in order. */
function mergeInto(existing: string[], fragments: readonly Fragment[], version: string): string[] {
  const result = existing.slice()
  const blockEnd = (from: number) => {
    let index = result.findIndex((line, at) => at > from && line.startsWith('### '))
    if (index < 0) index = result.length
    while (index > from + 1 && !result[index - 1]?.trim()) index -= 1
    return index
  }
  for (const [key, lines] of grouped(fragments)) {
    const heading = sectionHeading(key, version)
    if (!heading) {
      // The intro: after the existing intro paragraphs, before the first section.
      result.splice(blockEnd(0), 0, '', sectionBody(key, lines, version))
      continue
    }
    const at = result.indexOf(`### ${heading}`)
    if (at >= 0) {
      result.splice(blockEnd(at), 0, ...lines)
      continue
    }
    const order = sections.findIndex(section => section.key === key)
    const later = result.findIndex(line => {
      if (!line.startsWith('### ')) return false
      const found = sections.findIndex(section => line === `### ${sectionHeading(section.key, version)}`)
      return found > order
    })
    const insertAt = later >= 0 ? later : result.length
    const block = [`### ${heading}`, '', sectionBody(key, lines, version), '']
    if (insertAt === result.length && result.at(-1)?.trim()) block.unshift('')
    result.splice(insertAt, 0, ...block)
  }
  return result.join('\n').split('\n')
}

/**
 * CHANGELOG.md with the fragments assembled as `version`'s notes: a new section above the latest release's, or, for a
 * version whose notes already exist (after a prerelease), added to them. The text is returned unchanged without fragments.
 */
export function assembleChangelog(changelog: string, fragments: readonly Fragment[], version: string): string {
  if (!fragments.length) return changelog
  const target = notesVersion(version)
  const lines = changelog.split('\n')
  const existing = versionSections(lines).find(section => section.version === target)
  if (existing) {
    const body = lines.slice(existing.start, existing.end)
    while (body.length && !body.at(-1)?.trim()) body.pop()
    const merged = mergeInto(body, fragments, target)
    return [...lines.slice(0, existing.start), ...merged, '', ...lines.slice(existing.end)].join('\n')
  }
  const first = lines.findIndex(line => line.startsWith('## '))
  const at = first < 0 ? lines.length : first
  const head = lines.slice(0, at)
  while (head.length && !head.at(-1)?.trim()) head.pop()
  const rest = lines.slice(at)
  return [...head, '', renderSection(fragments, target).trimEnd(), ...(rest.length ? ['', ...rest] : [''])].join('\n')
}

/**
 * The release step: assembles every fragment into CHANGELOG.md as `version`'s notes and deletes them. Returns the files
 * it changed (CHANGELOG.md and each fragment), or throws the problems that keep a fragment from assembling.
 */
export function releaseFragments(root: string, version: string): string[] {
  const {fragments, problems} = readFragments(root)
  if (problems.length) {
    throw new Error(problems.map(found => `${found.file}${found.line === undefined ? '' : `:${found.line}`}: ${found.message}`).join('\n'))
  }
  if (!fragments.length) return []
  const before = readText(root, changelogFile) ?? '# Changelog\n'
  writeFileSync(join(root, changelogFile), assembleChangelog(before, fragments, version))
  for (const fragment of fragments) rmSync(join(root, fragment.file))
  return [changelogFile, ...fragments.map(fragment => fragment.file)]
}
