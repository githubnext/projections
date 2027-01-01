/*
 * Notices files grouped by license text: each distinct text once, after every package it covers. Node-only, like
 * `notices.mjs`, which re-exports these.
 */

/**
 * Sections of a notices file, keyed by their `===== name version (license) =====` heading.
 *
 * @param {string} text
 */
export function noticeSections(text) {
  const sections = new Map()
  const headings = [...text.matchAll(/^===== .+ =====$/gmu)]
  for (const [index, heading] of headings.entries()) {
    sections.set(heading[0], text.slice(heading.index, headings[index + 1]?.index ?? text.length).trimEnd())
  }
  return sections
}

// A copyright notice at the head of a license text, as its own line.
const copyrightLine = /^(?:copyright\b|\(c\)\s|©)/iu
// A title a license text may open with before its copyright notices ("MIT License", "The MIT License (MIT)").
const titleLine = /^[^.,;:]{1,60}$/u
// The lines a license's terms begin with right after its copyright notices, when no blank line separates them.
const termsLine = /^(?:permission|redistribution|licensed|use of this|this )/iu
// At most this many title lines before the copyright notices.
const maxTitleLines = 3

/** `text` without its leading blank lines and trailing whitespace, keeping its first line's indentation. */
const withoutBlankEdges = text => text.replace(/^(?:[ \t]*\n)+/u, '').trimEnd()

/**
 * A license text without the copyright notices it opens with: its `copyrights` (each with an "All rights reserved."
 * that follows it) and the rest, `terms`, which packages with the same license share. A text whose head doesn't read
 * as title, copyright notices, then terms, or that names no copyright, is kept whole.
 *
 * @param {string} text
 */
export function licenseTerms(text) {
  const lines = text.replaceAll(/\r\n?/gu, '\n').split('\n')
  const titles = []
  const notices = []
  let index = 0
  for (; index < lines.length; index += 1) {
    const line = lines[index].trim()
    if (!line) continue
    if (copyrightLine.test(line)) notices.push(line)
    else if (notices.length && /^all rights reserved\.?$/iu.test(line)) notices[notices.length - 1] += ` ${line}`
    else if (!notices.length && titles.length < maxTitleLines && titleLine.test(line)) titles.push(lines[index])
    else break
  }
  const rest = withoutBlankEdges(lines.slice(index).join('\n'))
  if (!notices.length || !rest || (lines[index - 1].trim() && !termsLine.test(lines[index].trim()))) {
    return {copyrights: [], terms: withoutBlankEdges(text.replaceAll(/\r\n?/gu, '\n'))}
  }
  return {copyrights: notices, terms: titles.length ? `${titles.join('\n')}\n\n${rest}` : rest}
}

/** One section's per-package lines (what precedes its license files) and its license files, by name. */
function sectionParts(section) {
  const body = section.slice(section.indexOf('\n') + 1)
  const markers = [...body.matchAll(/^--- (.+) ---$/gmu)]
  if (!markers.length) return {lines: [], files: [{name: '', text: body}]}
  const lines = body
    .slice(0, markers[0].index)
    .split('\n')
    .map(line => line.trim())
    .filter(Boolean)
  const files = markers.map((marker, index) => ({
    name: marker[1],
    text: body.slice(marker.index + marker[0].length, markers[index + 1]?.index ?? body.length),
  }))
  return {lines, files}
}

/**
 * Notices files as one, each distinct license text once: every package version the texts list (once, with the notes
 * and license files of every text that lists it) is named under each license text it ships, with its version and license, its license
 * file's name, and its own copyright notices and notes, and the text follows them. Texts that differ only in
 * whitespace count as one. `exclude` names packages the including app lists already.
 *
 * @param {string} title
 * @param {Iterable<string>} texts
 * @param {ReadonlySet<string>} [exclude]
 */
export function groupNotices(title, texts, exclude = new Set()) {
  // Each package version once, with the notes and license files of every text that lists it: two bundles that include
  // different files of one package each name the copyright notices of theirs.
  const sections = new Map()
  for (const text of texts) {
    for (const [heading, section] of noticeSections(text)) {
      if (exclude.has(heading.slice(6).split(' ')[0])) continue
      const {lines, files} = sectionParts(section)
      const found = sections.get(heading) ?? {lines: new Set(), files: new Map()}
      for (const line of lines) found.lines.add(line)
      for (const file of files) found.files.set(`${file.name}\n${file.text.replaceAll(/\s+/gu, ' ').trim()}`, file)
      sections.set(heading, found)
    }
  }
  const groups = new Map()
  for (const heading of [...sections.keys()].toSorted()) {
    const {lines, files} = sections.get(heading)
    const name = heading.slice(6, -6)
    for (const file of files.values()) {
      const {copyrights: notices, terms} = licenseTerms(file.text)
      const key = terms.replaceAll(/\s+/gu, ' ').trim()
      if (!groups.has(key)) groups.set(key, {terms, packages: new Map()})
      const packages = groups.get(key).packages
      const entry = packages.get(name) ?? {files: [], lines: new Set(lines)}
      if (file.name && !entry.files.includes(file.name)) entry.files.push(file.name)
      for (const line of notices) entry.lines.add(line)
      packages.set(name, entry)
    }
  }
  const printed = [...groups.values()].map(({terms, packages}, index) => {
    const names = [...packages].map(
      ([name, {files, lines}]) =>
        `- ${name}${files.length ? `: ${files.join(', ')}` : ''}${[...lines].map(line => `\n  ${line}`).join('')}`,
    )
    return `===== License text ${index + 1} of ${groups.size}, for ${packages.size} ${packages.size === 1 ? 'package' : 'packages'} =====\n${names.join('\n')}\n\n${terms}\n`
  })
  return `${title}\n\nEach license text appears once, after every package it covers: each package with its version and license, the name of its license file, and its own copyright notices.\n\n${printed.join('\n')}`
}
