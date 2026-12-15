// A release's GitHub notes: the body dist writes to dist-manifest.json (announcement_github_body: `## Release Notes`,
// the version's CHANGELOG.md section, then dist's install, download and attestation sections), fitted to the 125,000
// characters GitHub allows a release body. Too long, its Fixes section becomes a link to the tag's CHANGELOG.md; still too
// long, so do the whole notes. release-approval.yml drafts the release with them, and dist publishes that draft
// (create-release = false in dist-workspace.toml), so the notes never pass through an environment variable, which Linux
// limits to 128 KiB (v0.3.5 failed there), and a release never fails at its last step over its notes' length.
// docs/maintainers/releasing.md#release-notes.
//
//   node tools/scripts/release-notes.mjs draft --manifest dist-manifest.json --tag v0.2.0 --out DIR [--changelog CHANGELOG.md]
//       writes DIR/title, DIR/prerelease (true or false) and DIR/notes.md, the body fitted to the limit
//   node tools/scripts/release-notes.mjs check [--manifest plan.json]
//       fails unless the body fits as it is, or if dist's manifest holds text GitHub Actions masks as a secret, which
//       would empty the plan job's output (tools/cli/src/lib/masked-text.ts). Without a manifest, the release this
//       checkout would cut: unless its tag exists, it plans it with `dist plan --tag` (DIST names dist), as CI's
//       release-config job does for the release pull request. A tagged version's notes are already released, so it
//       leaves them alone.
import {spawnSync} from 'node:child_process'
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs'
import {join, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parseArgs} from 'node:util'

/** The most characters GitHub accepts in a release body. tools/cli/src/lib/release-notes.ts checks against it too. */
export const releaseBodyLimit = 125_000

/** A body's length as GitHub counts it, or more: UTF-16 code units are never fewer than characters. */
export const bodyLength = text => text.length

const notesHeading = '## Release Notes'

const fenceMarker = line => /^\s{0,3}(\x60{3,}|~{3,})/u.exec(line)?.[1]

/** A version's heading in CHANGELOG.md, which always starts a section: no fence runs across one. */
const versionHeading = /^## v\d/u

/**
 * Which `lines` are in fenced code, fences included. A fence closes only before the next line `boundary` matches, and
 * one that doesn't is taken as text, so a stray fence can't pair with a later one and hide the headings between.
 */
function fencedLines(lines, boundary) {
  const fenced = lines.map(() => false)
  for (let index = 0; index < lines.length; index += 1) {
    const open = fenceMarker(lines[index])
    if (!open) continue
    let close = -1
    for (let at = index + 1; at < lines.length && !boundary?.test(lines[at]); at += 1) {
      const marker = fenceMarker(lines[at])
      if (marker?.startsWith(open.charAt(0)) && marker.length >= open.length && lines[at].trim() === marker) {
        close = at
        break
      }
    }
    if (close < 0) continue
    fenced.fill(true, index, close + 1)
    index = close
  }
  return fenced
}

/** Each Markdown heading outside fenced code: its level, text and the offset its line starts at. */
function headings(markdown, boundary) {
  const found = []
  const lines = markdown.split('\n')
  const fenced = fencedLines(lines, boundary)
  let offset = 0
  for (const [index, line] of lines.entries()) {
    const heading = fenced[index] ? undefined : /^(#{1,6})[ \t](.*)$/u.exec(line)
    if (heading) {
      // Without an optional closing sequence of #s.
      const text = heading[2].trim()
      const closing = text.search(/[ \t]#+$/u)
      found.push({level: heading[1].length, text: closing < 0 ? text : text.slice(0, closing).trimEnd(), offset})
    }
    offset += line.length + 1
  }
  return found
}

/** GitHub's heading anchor: lowercase, punctuation other than `-` and `_` dropped, each space a hyphen. */
const slug = text =>
  text
    .toLowerCase()
    .replaceAll(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, '')
    .replaceAll(' ', '-')

/**
 * The anchors, in CHANGELOG.md as GitHub renders it, of `tag`'s section (or for a prerelease without one its base
 * version's) and of that section's Fixes heading, each '' when there is none.
 */
export function changelogAnchors(changelog, tag) {
  const all = headings(changelog, versionHeading)
  const seen = new Map()
  const anchors = all.map(heading => {
    const base = slug(heading.text)
    const count = seen.get(base) ?? 0
    seen.set(base, count + 1)
    return count ? `${base}-${count}` : base
  })
  const version = tag.replace(/^v/u, '')
  const candidates = [version, version.replace(/-.*$/u, '')]
  for (const candidate of candidates) {
    const start = all.findIndex(heading => heading.level === 2 && heading.text === `v${candidate}`)
    if (start < 0) continue
    for (let index = start + 1; index < all.length && all[index].level > 2; index += 1) {
      if (all[index].level === 3 && all[index].text === 'Fixes') return {section: anchors[start], fixes: anchors[index]}
    }
    return {section: anchors[start], fixes: ''}
  }
  return {section: '', fixes: ''}
}

/** The headings dist writes after the notes, the first of which ends them. */
const distHeadings = [/^## Install /u, /^## Download /u, /^## Verifying GitHub Artifact Attestations$/u]

/**
 * Where in `body` its `## Release Notes` and their `### Fixes` run, as `[start, end)` offsets. dist writes the body as
 * `## Release Notes`, `changelog` (its announcement_changelog) and its own sections, so the notes end where `changelog`
 * does; without it, at the last of dist's first heading, as the notes come before them. Fences are read in the notes
 * alone, so one there can't pair with a fence in dist's sections.
 */
function regions(body, changelog) {
  const prefix = `${notesHeading}\n\n`
  if (!body.startsWith(prefix)) return {}
  let notesEnd
  if (changelog !== undefined && body.startsWith(changelog, prefix.length)) {
    notesEnd = prefix.length + changelog.length
    while (body.charAt(notesEnd) === '\n') notesEnd += 1
  } else {
    const lines = body.split('\n')
    const offsets = []
    let offset = 0
    for (const line of lines) {
      offsets.push(offset)
      offset += line.length + 1
    }
    const first = distHeadings.find(heading => lines.some(line => heading.test(line)))
    const index = first ? lines.findLastIndex(line => first.test(line)) : -1
    notesEnd = index < 0 ? body.length : offsets[index]
  }
  const all = headings(body.slice(0, notesEnd))
  const fixes = all.findIndex(heading => heading.level === 3 && heading.text === 'Fixes')
  const fixesEnd = fixes < 0 ? undefined : (all.slice(fixes + 1).find(heading => heading.level <= 3)?.offset ?? notesEnd)
  return {notes: [0, notesEnd], ...(fixes < 0 ? {} : {fixes: [all[fixes].offset, fixesEnd]})}
}

/** The Fixes section's length in `body`, or 0 without one. */
export function fixesLength(body, changelog) {
  const {fixes} = regions(body, changelog)
  return fixes ? bodyLength(body.slice(fixes[0], fixes[1])) : 0
}

const splice = (text, [start, end], replacement) => `${text.slice(0, start)}${replacement}${text.slice(end)}`

/**
 * `body` fitted to `limit`: as it is, else with its Fixes section a link to `fixesUrl`, else with its release notes a link to `notesUrl`
 * that link. `shortened` says which; it throws only if dist's own sections are over the limit.
 */
export function fitReleaseBody(body, {changelog, fixesUrl, notesUrl = fixesUrl, limit = releaseBodyLimit}) {
  if (bodyLength(body) <= limit) return {body, shortened: undefined}
  const allows = `the ${limit.toLocaleString('en-US')} characters GitHub allows a release`
  const {notes, fixes} = regions(body, changelog)
  if (fixes) {
    const linked = splice(
      body,
      fixes,
      `### Fixes\n\nThis release's fixes are in [CHANGELOG.md](${fixesUrl}): with them, these notes are longer than ${allows}.\n\n`,
    )
    if (bodyLength(linked) <= limit) return {body: linked, shortened: 'fixes'}
  }
  // Without notes to shorten, the body as it is is dist's alone.
  let rest = body
  if (notes) {
    rest = splice(
      body,
      notes,
      `${notesHeading}\n\nThis release's notes are in [CHANGELOG.md](${notesUrl}): they're longer than ${allows}.\n\n`,
    )
    if (bodyLength(rest) <= limit) return {body: rest, shortened: 'notes'}
  }
  throw new Error(`The release body is ${bodyLength(rest).toLocaleString('en-US')} characters with its notes a link, over ${allows}`)
}

/** Why `manifest`'s body doesn't fit a GitHub release, and what to shorten, or undefined when it fits. */
export function checkReleaseBody(manifest, limit = releaseBodyLimit) {
  const body = manifest.announcement_github_body ?? ''
  const length = bodyLength(body)
  if (length <= limit) return undefined
  const tag = manifest.announcement_tag ?? 'This release'
  const over = length - limit
  const changelog = manifest.announcement_changelog
  const fixes = fixesLength(body, changelog)
  const format = number => number.toLocaleString('en-US')
  // Whether the link that replaces Fixes leaves the body within the limit, as the release would write it.
  const fixesUrl = `https://github.com/${process.env.GITHUB_REPOSITORY || 'githubnext/projections'}/blob/${tag}/CHANGELOG.md#fixes`
  let linked = false
  try {
    linked = fixes > 0 && fitReleaseBody(body, {changelog, fixesUrl, limit}).shortened === 'fixes'
  } catch {
    // dist's own sections are over the limit: no link is enough.
  }
  const advice = linked
    ? `moving its Fixes section (${format(fixes)} characters) to a link to CHANGELOG.md is enough`
    : fixes
      ? `its Fixes section is only ${format(fixes)} characters, so trim other sections too`
      : 'trim its sections'
  return `${tag}'s GitHub release body would be ${format(length)} characters, ${format(over)} over the ${format(limit)} GitHub allows. Shorten its CHANGELOG.md section by at least ${format(over)} characters before tagging: ${advice}. Tagged as it is, the release still publishes, with its Fixes section (or all its notes) replaced by a link to CHANGELOG.md.`
}

/**
 * The manifest `dist plan` writes for the release this checkout would cut, or undefined once its tag exists: a tagged
 * version's notes are released. If the tags can't be listed, it plans anyway, so the check never passes unchecked.
 */
function untaggedPlan(root) {
  const cargo = readFileSync(join(root, 'Cargo.toml'), 'utf8')
  const version = /^\[workspace\.package\][^[]+?^version\s*=\s*"([^"]+)"/mu.exec(cargo)?.[1]
  if (!version) throw new Error('Cargo.toml has no [workspace.package] version')
  const tag = `v${version}`
  const {GITHUB_SERVER_URL: server, GITHUB_REPOSITORY: repository} = process.env
  const remote = server && repository ? `${server}/${repository}.git` : 'origin'
  const listed = spawnSync('git', ['ls-remote', '--exit-code', '--tags', remote, `refs/tags/${tag}`], {cwd: root, encoding: 'utf8'})
  if (listed.status === 0) return {tag}
  const planned = spawnSync(process.env.DIST || 'dist', ['plan', `--tag=${tag}`, '--output-format=json'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
  if (planned.error || planned.status !== 0) {
    throw new Error(`dist plan --tag=${tag} failed: ${planned.error?.message ?? planned.stderr.trim()}`)
  }
  return {tag, manifest: JSON.parse(planned.stdout)}
}

// Run as a script, not imported.
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const {positionals, values} = parseArgs({
    allowPositionals: true,
    options: {manifest: {type: 'string'}, tag: {type: 'string'}, out: {type: 'string'}, changelog: {type: 'string'}},
  })
  const [command] = positionals
  const fail = message => {
    console.error(message)
    process.exit(1)
  }
  if (!['draft', 'check'].includes(command) || (command === 'draft' && !values.manifest)) {
    fail('Usage: release-notes.mjs draft --manifest FILE --tag TAG --out DIR [--changelog FILE] | check [--manifest FILE]')
  }
  const planned = values.manifest ? undefined : untaggedPlan(fileURLToPath(new URL('../../', import.meta.url)))
  if (planned && !planned.manifest) {
    console.log(`${planned.tag} is tagged, so its notes are already released.`)
    process.exit(0)
  }
  const manifest = planned?.manifest ?? JSON.parse(readFileSync(values.manifest, 'utf8'))
  if (command === 'check') {
    const problem = checkReleaseBody(manifest)
    if (problem) fail(`::error file=CHANGELOG.md,title=Release notes too long::${problem}`)
    // Imported here, not above: release-approval.yml checks out this script alone to draft the notes.
    const {maskedText} = await import('../cli/src/lib/masked-text.ts')
    const masked = maskedText(JSON.stringify(manifest))
    if (masked) fail(`::error file=CHANGELOG.md,title=Release notes the runner would mask::${masked}`)
    console.log(
      `${manifest.announcement_tag}'s GitHub release body is ${bodyLength(manifest.announcement_github_body ?? '').toLocaleString('en-US')} characters, within the ${releaseBodyLimit.toLocaleString('en-US')} GitHub allows.`,
    )
  } else {
    const {tag, out} = values
    if (!tag || !out) fail('draft takes --tag and --out')
    if (manifest.announcement_tag !== tag) fail(`dist-manifest.json announces ${manifest.announcement_tag}, not ${tag}`)
    const changelog = values.changelog ? readFileSync(values.changelog, 'utf8') : ''
    const anchors = changelogAnchors(changelog, tag)
    const server = process.env.GITHUB_SERVER_URL || 'https://github.com'
    const repository = process.env.GITHUB_REPOSITORY || 'githubnext/projections'
    const url = anchor => `${server}/${repository}/blob/${tag}/CHANGELOG.md${anchor ? `#${anchor}` : ''}`
    const fixesUrl = url(anchors.fixes || anchors.section)
    const notesUrl = url(anchors.section)
    const body = manifest.announcement_github_body ?? ''
    const fitted = fitReleaseBody(body, {changelog: manifest.announcement_changelog, fixesUrl, notesUrl})
    mkdirSync(out, {recursive: true})
    writeFileSync(join(out, 'title'), manifest.announcement_title ?? tag)
    // A prerelease's draft is one already, so publishing it by hand can't make it stable.
    writeFileSync(join(out, 'prerelease'), String(manifest.announcement_is_prerelease === true))
    writeFileSync(join(out, 'notes.md'), fitted.body)
    if (fitted.shortened) {
      const what = fitted.shortened === 'fixes' ? 'its Fixes section' : 'its release notes'
      console.log(
        `::warning title=Release notes shortened::${tag}'s notes are ${bodyLength(body).toLocaleString('en-US')} characters, over the ${releaseBodyLimit.toLocaleString('en-US')} GitHub allows a release, so ${what} became a link to ${fitted.shortened === 'fixes' ? fixesUrl : notesUrl}.`,
      )
    }
    console.log(`${tag}: ${bodyLength(fitted.body).toLocaleString('en-US')} characters of notes`)
  }
}
