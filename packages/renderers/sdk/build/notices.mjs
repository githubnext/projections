import {existsSync, readFileSync, readdirSync, statSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'

/*
 * Third-party license notices for browser bundles, derived from the modules a
 * bundle actually contains. Node-only (outside `src`, which stays
 * browser-portable): renderer builds (`./vite`) and hosts that serve renderer
 * bundles use it at build time.
 */

const packageRoot = /^(.*[\\/]node_modules[\\/](?:@[^\\/]+[\\/])?[^\\/]+)[\\/]/u
// Third-party data vendored into this repository: `vendor/<name>/` with a `vendor.json` ({name, version, license}) and
// the upstream license file.
const vendorRoot = /^(.*[\\/]vendor[\\/][^\\/]+)[\\/]/u
const licenseFile = /^(?:licen[cs]e|copying|notice)(?:[-_.].*)?$/iu
// Licenses whose binary-form distribution must say where the source is.
const sourceRequired = /\b(?:EPL|MPL|LGPL|GPL|CDDL|EUPL|CPL)\b/u

/** An SPDX expression's first `OR` alternative, without parentheses: `(MPL-2.0 OR Apache-2.0)` is MPL-2.0. */
function firstAlternative(expression) {
  const words = expression.split(/\s+/u)
  const or = words.indexOf('OR', 1)
  return words
    .slice(0, or < 0 ? undefined : or)
    .join(' ')
    .replaceAll(/[()]/gu, '')
    .trim()
}

/**
 * The npm packages among a bundle's module IDs (as Rollup or esbuild report
 * them, with or without plugin prefixes and queries), except this
 * repository's own `@githubnext/*` packages, and third-party data vendored
 * into it (a `vendor/<name>/` directory with a `vendor.json`), in name order.
 *
 * @param {Iterable<string>} moduleIds
 * @returns {import('./notices.d.mts').BundledPackage[]}
 */
export function bundledPackages(moduleIds) {
  const found = new Map()
  for (const id of moduleIds) {
    const unprefixed = id.replace(/^\0/u, '')
    const query = unprefixed.indexOf('?')
    const file = query < 0 ? unprefixed : unprefixed.slice(0, query)
    const match = packageRoot.exec(file)
    // Vendored data is attributed wherever it is, including inside an installed package (`@githubnext/projections-sdk`
    // ships the SDK's `vendor/linguist` beside its bundles).
    const vendored = vendorRoot.exec(file)
    if (vendored && (!match || vendored[1].length > match[1].length) && existsSync(join(vendored[1], 'vendor.json'))) {
      const directory = vendored[1]
      if (!found.has(directory)) {
        const manifest = JSON.parse(readFileSync(join(directory, 'vendor.json'), 'utf8'))
        found.set(directory, {name: manifest.name, version: manifest.version, license: manifest.license ?? '', directory, files: []})
      }
      continue
    }
    if (!match || !existsSync(join(match[1], 'package.json'))) continue
    const directory = match[1]
    let entry = found.get(directory)
    if (!entry) {
      const manifest = JSON.parse(readFileSync(join(directory, 'package.json'), 'utf8'))
      if (manifest.name.startsWith('@githubnext/')) continue
      entry = {
        name: manifest.name,
        version: manifest.version,
        license: typeof manifest.license === 'string' ? manifest.license : '',
        directory,
        files: [],
      }
      found.set(directory, entry)
    }
    if (existsSync(file) && !entry.files.includes(file)) entry.files.push(file)
  }
  return [...found.values()].toSorted((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : a.version < b.version ? -1 : 1))
}

/** @param {readonly string[]} files */
function copyrights(files) {
  const lines = new Set()
  for (const file of files) {
    for (const match of readFileSync(file, 'utf8').matchAll(/Copyright\s+(?:\(c\)|©)[^\n]*/giu)) {
      lines.add(match[0].replace(/[\s*/]+$/u, '').trim())
    }
  }
  return [...lines].toSorted()
}

/** @param {string} directory @returns {string[]} */
function scripts(directory) {
  return readdirSync(directory, {withFileTypes: true}).flatMap(file =>
    file.isDirectory() && file.name !== 'node_modules'
      ? scripts(join(directory, file.name))
      : file.isFile() && /\.[cm]?js$/u.test(file.name)
        ? [join(directory, file.name)]
        : [],
  )
}

/** @param {string} directory */
function repository(directory) {
  const manifest = JSON.parse(readFileSync(join(directory, 'package.json'), 'utf8'))
  const url = typeof manifest.repository === 'string' ? manifest.repository : manifest.repository?.url
  return url
    ?.replace(/^git\+/u, '')
    .replace(/^git:\/\//u, 'https://')
    .replace(/\.git$/u, '')
}

/**
 * The notice for one bundled package: its license files, every copyright
 * line in the files the bundle includes and, for licenses that require it
 * (EPL, MPL, (L)GPL and similar), where its unmodified source is. Throws when
 * the package declares no license, so a bundle never ships unattributed code.
 *
 * @param {import('./notices.d.mts').BundledPackage} entry
 */
export function packageNotice(entry) {
  const licenses = readdirSync(entry.directory)
    .filter(name => licenseFile.test(name) && statSync(join(entry.directory, name)).isFile())
    .toSorted()
  if (!licenses.length && !entry.license) {
    throw new Error(`Bundled package ${entry.name}@${entry.version} has no license file or license field`)
  }
  const lines = [`===== ${entry.name} ${entry.version} (${entry.license || 'see license file'}) =====`]
  const copyleft = sourceRequired.test(entry.license)
  if (copyleft) {
    const source = repository(entry.directory)
    if (!source) throw new Error(`Bundled package ${entry.name}@${entry.version} (${entry.license}) declares no repository for its source`)
    const elected = firstAlternative(entry.license)
    lines.push(`Distributed under ${elected}. Source: ${source}/tree/${entry.version}, unmodified.`)
  }
  // Copyleft packages are attributed from every script they publish, not just those bundled.
  lines.push(...copyrights(copyleft ? [...new Set([...entry.files, ...scripts(entry.directory)])] : entry.files))
  if (!licenses.length) lines.push(`Licensed under ${entry.license} (declared in its package.json; the package ships no license file).`)
  for (const name of licenses) lines.push(`--- ${name} ---`, readFileSync(join(entry.directory, name), 'utf8').trimEnd())
  return `${lines.join('\n')}\n`
}

/** The SDK's own fonts (`fonts.css`), by family. */
const bundledFonts = [
  ['Projector Sans', 'projector-sans.woff2'],
  ['Projector Mono', 'projector-mono.woff2'],
]

/**
 * The SDK's font files a bundle's `css` declares a face of, as paths under `vendor/fonts/`: module IDs for
 * `bundleNotices`, which attributes them to the fonts' licenses. A stylesheet's assets aren't modules of the bundle's
 * script, so its fonts are found in its text.
 *
 * @param {string} css
 * @returns {string[]}
 */
export function bundledFontFiles(css) {
  // The families of the stylesheet's faces, read in one pass: each `@font-face` block runs to the first `}` after it.
  const families = new Set()
  for (let start = css.indexOf('@font-face'); start >= 0; start = css.indexOf('@font-face', start + 1)) {
    const open = css.indexOf('{', start)
    const close = open < 0 ? -1 : css.indexOf('}', open)
    if (close < 0) break
    for (const declaration of css.slice(open + 1, close).split(';')) {
      const colon = declaration.indexOf(':')
      if (colon >= 0 && declaration.slice(0, colon).trim() === 'font-family') {
        families.add(
          declaration
            .slice(colon + 1)
            .trim()
            .replaceAll(/^["']|["']$/gu, ''),
        )
      }
    }
    start = close
  }
  return bundledFonts
    .filter(([family]) => families.has(family))
    .map(([, file]) => fileURLToPath(new URL(`../vendor/fonts/${file}`, import.meta.url)))
}

/**
 * A notices file for a bundle built from `moduleIds`, introduced by `title`.
 *
 * @param {string} title
 * @param {Iterable<string>} moduleIds
 */
export function bundleNotices(title, moduleIds) {
  const packages = bundledPackages(moduleIds)
  return `${title}\n\n${packages.length ? packages.map(packageNotice).join('\n') : 'This bundle includes no third-party packages.\n'}`
}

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

/**
 * Merges notices files into one, each package version once, in heading order.
 * `exclude` names packages the including app lists already.
 *
 * @param {string} title
 * @param {Iterable<string>} texts
 * @param {ReadonlySet<string>} [exclude]
 */
export function mergeNotices(title, texts, exclude = new Set()) {
  const sections = new Map()
  for (const text of texts) {
    for (const [heading, section] of noticeSections(text)) {
      if (!exclude.has(heading.slice(6).split(' ')[0])) sections.set(heading, section)
    }
  }
  return `${title}\n\n${[...sections]
    .toSorted(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([, section]) => section)
    .join('\n\n')}\n`
}
