import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import test from 'node:test'
import {changelogProblems, hasPullRequestFragment, parseFragment, readFragments} from '../src/lib/changelog.ts'
import {assembleChangelog, releaseFragments, renderSection} from '../src/lib/changelog-notes.ts'
import {changelogReport} from '../src/commands/changelog.ts'
import {checkReport, preflightReport} from '../src/commands/work/check.ts'
import {distAllowance, notesLengthProblems, releaseBodyLimit, versionNotes} from '../src/lib/release-notes.ts'

const fragment = (section: string, ...lines: string[]) => `---\nsection: ${section}\n---\n\n${lines.join('\n')}\n`

const changelog = [
  '# Changelog',
  '',
  'What changed in each release.',
  '',
  '## v0.3.1',
  '',
  '### Behaviour changes in 0.3.1',
  '',
  '- **Old** (#1).',
  '',
  '## v0.3.0',
  '',
  '### Fixes',
  '',
  '- **Older** (#0).',
  '',
].join('\n')

/** A repository with CHANGELOG.md and the given fragments in changelog.d/. */
function repository(fragments: Record<string, string>, text = changelog): string {
  const root = mkdtempSync(join(tmpdir(), 'tools-changelog-'))
  mkdirSync(join(root, 'changelog.d'))
  writeFileSync(join(root, 'CHANGELOG.md'), text)
  writeFileSync(join(root, 'changelog.d/README.md'), '# Changelog fragments\n')
  for (const [name, body] of Object.entries(fragments)) writeFileSync(join(root, 'changelog.d', name), body)
  return root
}

test('a fragment names its section and holds one-line list items', () => {
  const parsed = parseFragment('changelog.d/12.md', fragment('fixes', '- **A fix** (#12). Why.', '  - A detail.'))
  assert.deepEqual(parsed.problems, [])
  assert.deepEqual(parsed.fragment, {file: 'changelog.d/12.md', section: 'fixes', lines: ['- **A fix** (#12). Why.', '  - A detail.']})
})

test('release notes hold no text GitHub Actions masks, which would empty the release plan output', () => {
  const masked = (line: string) => parseFragment('changelog.d/12.md', fragment('fixes', line)).problems.map(({line: at}) => at)
  for (const line of [
    '- **Keyed** (#12): sent as `Authorization: Bearer KEY`, as before.',
    '- **Basic** (#12): `Authorization: Basic dXNlcjpwYXNzd29yZA==`.',
    '- **Token** (#12): `Authorization: token abc`.',
    '- **Header** (#12): `Authorization: Basic KEY`.',
    '- **PAT** (#12): a `ghp_0123456789abcdef` in the log.',
  ]) {
    assert.deepEqual(masked(line), [5], line)
  }
  // Prose the runner left unmasked in v0.7.0-rc.1's plan.
  for (const line of [
    "- **Link** (#12): catch the link's token from a tab, and uses no token on any host.",
    '- **Kit** (#12): basic renderers.',
  ]) {
    assert.deepEqual(masked(line), [], line)
  }
  const root = repository({}, `${changelog}\n- **Keyed** (#9): \`Authorization: Bearer KEY\`.\n`)
  try {
    assert.deepEqual(
      changelogProblems(root).map(({file, line}) => [file, line]),
      [['CHANGELOG.md', changelog.split('\n').length + 1]],
    )
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('a malformed fragment says what to fix, at its line', () => {
  const messages = (file: string, text: string) =>
    parseFragment(file, text).problems.map(({line, message}) => [line, message.split(':')[0]])
  assert.deepEqual(messages('changelog.d/12.md', '- no front matter\n'), [[1, 'A fragment starts with front matter naming its section']])
  assert.match(String(messages('changelog.d/12.md', fragment('bugs', '- x'))[0]?.[1]), /"bugs" is not a section/u)
  assert.deepEqual(messages('changelog.d/12.md', fragment('fixes', '- **A fix**', 'wrapped onto a second line.')), [
    [6, 'Every line is a list item ("- …", nested "  - …"), and each item stays on one line'],
  ])
  assert.deepEqual(messages('changelog.d/12.md', fragment('fixes', '### Fixes', '- x')), [[5, 'A fragment has no headings']])
  assert.deepEqual(messages('changelog.d/12.md', fragment('intro', '- not a list')), [[5, 'The intro is paragraphs, not a list']])
  assert.deepEqual(messages('changelog.d/12.md', fragment('fixes')), [[3, 'The fragment has no entries']])
  assert.match(String(messages('changelog.d/Fix_It.md', fragment('fixes', '- x'))[0]?.[1]), /named for its pull request/u)
})

test('notes list sections in order, fragments by pull request number then slug, versioned headings carry the version', () => {
  const root = repository({
    'zeta.md': fragment('fixes', '- **Slug z**.'),
    '100.md': fragment('fixes', '- **Fix 100** (#100).'),
    '9.md': fragment('fixes', '- **Fix 9** (#9).'),
    'alpha.md': fragment('fixes', '- **Slug a**.'),
    '50.md': fragment('behaviour-changes', '- **Changed** (#50).'),
    '51.md': fragment('renderer-authors', '- **Renamed** (#51).'),
    'intro.md': fragment('intro', 'Projections 0.3.2 fixes things.', '', 'Read the behaviour changes.'),
  })
  try {
    const {fragments, problems} = readFragments(root)
    assert.deepEqual(problems, [])
    assert.equal(
      renderSection(fragments, '0.3.2'),
      `${[
        '## v0.3.2',
        'Projections 0.3.2 fixes things.\n\nRead the behaviour changes.',
        '### Behaviour changes in 0.3.2',
        '- **Changed** (#50).',
        '### For renderer authors in 0.3.2',
        'Upgrade `@githubnext/projections-sdk` to `https://github.com/githubnext/projections/releases/download/v0.3.2/githubnext-projections-sdk-0.3.2.tgz` together with the 0.3.2 CLI.\n\n- **Renamed** (#51).',
        '### Fixes',
        '- **Fix 9** (#9).\n- **Fix 100** (#100).\n- **Slug a**.\n- **Slug z**.',
      ].join('\n\n')}\n`,
    )
    assert.match(renderSection(fragments), /^## Unreleased\n[\s\S]*\n### Behaviour changes\n/u)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("the release step writes the version's notes above the latest release and deletes the fragments", () => {
  const root = repository({'7.md': fragment('fixes', '- **Fix** (#7).')})
  try {
    assert.deepEqual(releaseFragments(root, '0.3.2'), ['CHANGELOG.md', 'changelog.d/7.md'])
    assert.equal(
      readFileSync(join(root, 'CHANGELOG.md'), 'utf8'),
      changelog.replace('## v0.3.1', '## v0.3.2\n\n### Fixes\n\n- **Fix** (#7).\n\n## v0.3.1'),
    )
    assert.equal(existsSync(join(root, 'changelog.d/7.md')), false)
    assert.equal(existsSync(join(root, 'changelog.d/README.md')), true)
    assert.deepEqual(releaseFragments(root, '0.3.3'), [], 'nothing to assemble, nothing changed')
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("a release after its prerelease adds to the prerelease's notes, in section order", () => {
  const beta = assembleChangelog(changelog, readFragmentsOf({'8.md': fragment('fixes', '- **Beta fix** (#8).')}), '0.3.2-beta.1')
  assert.match(beta, /## v0\.3\.2\n\n### Fixes\n\n- \*\*Beta fix\*\* \(#8\)\.\n\n## v0\.3\.1/u)
  const final = assembleChangelog(
    beta,
    readFragmentsOf({
      '9.md': fragment('fixes', '- **Final fix** (#9).'),
      '10.md': fragment('behaviour-changes', '- **Changed** (#10).'),
    }),
    '0.3.2',
  )
  assert.equal(
    final.slice(0, final.indexOf('## v0.3.1')),
    [
      '# Changelog',
      '',
      'What changed in each release.',
      '',
      '## v0.3.2',
      '',
      '### Behaviour changes in 0.3.2',
      '',
      '- **Changed** (#10).',
      '',
      '### Fixes',
      '',
      '- **Beta fix** (#8).',
      '- **Final fix** (#9).',
      '',
      '',
    ].join('\n'),
  )
})

test('a fragment problem stops the release step before anything changes, and the gate reports a hand-written Unreleased section', () => {
  const root = repository(
    {'7.md': fragment('fixes', '- ok'), '8.md': fragment('nope', '- x')},
    changelog.replace('## v0.3.1', '## Unreleased\n\n## v0.3.1'),
  )
  try {
    assert.throws(() => releaseFragments(root, '0.3.2'), /changelog\.d\/8\.md:2: "nope" is not a section/u)
    assert.equal(existsSync(join(root, 'changelog.d/7.md')), true)
    assert.deepEqual(
      changelogProblems(root).map(({file, line}) => [file, line]),
      [
        ['changelog.d/8.md', 2],
        ['CHANGELOG.md', 5],
      ],
    )
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

/** Fragments parsed from texts by file name, in assembly order. */
function readFragmentsOf(texts: Record<string, string>) {
  const root = repository(texts)
  try {
    return readFragments(root).fragments
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
}

test("a prerelease's notes name its base version but its own tarball, and the final release's notes upgrade to the final", () => {
  const authors = readFragmentsOf({'51.md': fragment('renderer-authors', '- **Renamed** (#51).')})
  const tarball = (release: string) =>
    `https://github.com/githubnext/projections/releases/download/v${release}/githubnext-projections-sdk-${release}.tgz\` together with the ${release} CLI.`
  const preview = renderSection(authors, '0.3.2-beta.1')
  assert.match(preview, /^## v0\.3\.2\n\n### For renderer authors in 0\.3\.2\n/u)
  assert.ok(preview.includes(tarball('0.3.2-beta.1')))
  const beta = assembleChangelog(changelog, authors, '0.3.2-beta.1')
  assert.ok(beta.includes(tarball('0.3.2-beta.1')))
  const final = assembleChangelog(beta, [], '0.3.2')
  assert.ok(
    final.includes(tarball('0.3.2')) && !final.includes('beta.1'),
    'the final release, with no new fragments, still updates the line',
  )
  assert.equal(assembleChangelog(final, [], '0.3.2'), final, 'nothing more to change')
})

test("a final release that adds a section after the prerelease's last keeps one blank line before the next release", () => {
  const beta = assembleChangelog(changelog, readFragmentsOf({'8.md': fragment('behaviour-changes', '- **Changed** (#8).')}), '0.3.2-beta.1')
  const final = assembleChangelog(beta, readFragmentsOf({'9.md': fragment('fixes', '- **Fix** (#9).')}), '0.3.2')
  assert.ok(final.includes('### Fixes\n\n- **Fix** (#9).\n\n## v0.3.1'), final)
})

test("a release's notes too long for a GitHub release fail before tagging, saying what to shorten", t => {
  // One line of fixes, long enough that the notes leave no room for dist's install and download sections.
  const fix = (length: number) => `- **Fix** (#1). ${'x'.repeat(length)}`
  const budget = releaseBodyLimit - distAllowance
  const root = repository({'2.md': fragment('fixes', fix(budget))})
  t.after(() => rmSync(root, {recursive: true, force: true}))
  // Before the bump: the fragments' notes as 0.3.2's.
  const before = changelogReport(root, {version: '0.3.2'})
  assert.equal(before.status, 'fail')
  assert.ok(before.length !== undefined && before.length > budget)
  assert.match(before.problems[0]?.message ?? '', /v0\.3\.2's release notes are [\d,]+ characters/u)
  // The notes are still fragments, so that's what to shorten.
  assert.equal(before.problems[0]?.file, 'changelog.d')
  assert.match(before.problems[0].message, /trimming the fixes fragments in changelog\.d\/ .* is enough/u)
  assert.match(before.next[0] ?? '', /notes in changelog\.d .*npm run tools -- changelog 0\.3\.2/u)
  // Without a version it only checks the fragments, so a released version's long notes never fail it.
  assert.equal(changelogReport(root, {}).status, 'pass')

  // After the bump the section is in CHANGELOG.md, and the problem points at its heading.
  releaseFragments(root, '0.3.2')
  const after = changelogReport(root, {version: '0.3.2'})
  assert.equal(after.problems[0]?.file, 'CHANGELOG.md')
  assert.match(after.problems[0].message, /moving its Fixes section \([\d,]+ characters\) to a link to CHANGELOG\.md is enough/u)
  assert.equal(readFileSync(join(root, 'CHANGELOG.md'), 'utf8').split('\n')[(after.problems[0].line ?? 0) - 1], '## v0.3.2')

  // Notes within the budget pass.
  const short = repository({'2.md': fragment('fixes', fix(1000))})
  t.after(() => rmSync(short, {recursive: true, force: true}))
  assert.equal(changelogReport(short, {version: '0.3.2'}).status, 'pass')
})

test("a heading in fenced code neither ends a version's notes nor its Fixes, and linking Fixes must leave room for the link", () => {
  const text = [
    '## v0.3.2',
    '',
    '### Fixes',
    '',
    '- **Fix** (#1).',
    '```md',
    '## Example',
    '### Other',
    '```',
    '- **More** (#2).',
    '',
    '## v0.3.1',
    '',
    '- Old.',
  ].join('\n')
  assert.match(versionNotes(text, '0.3.2')?.notes ?? '', /- \*\*More\*\* \(#2\)\.$/u)
  assert.equal(versionNotes(text, '0.3.1')?.notes, '- Old.')
  const budget = releaseBodyLimit - distAllowance
  const notes = (fixes: number, room = 100) => `${'i'.repeat(budget - room)}\n\n### Fixes\n\n${'f'.repeat(fixes)}`
  // Fixes a little longer than the excess, but not by the link that would replace them.
  assert.match(notesLengthProblems(notes(600), '0.3.2')[0]?.message ?? '', /its Fixes section is only [\d,]+ characters/u)
  assert.match(notesLengthProblems(notes(2000, 1000), '0.3.2')[0]?.message ?? '', /moving its Fixes section .* is enough/u)
  // The Fixes section runs past a heading in fenced code.
  const fenced = `${'i'.repeat(budget - 1000)}\n\n### Fixes\n\n\x60\x60\x60\n### Not a heading\n\x60\x60\x60\n${'f'.repeat(2000)}`
  assert.match(notesLengthProblems(fenced, '0.3.2')[0]?.message ?? '', /moving its Fixes section .* is enough/u)
})

test("a prerelease's notes are checked where dist reads them: its own section if CHANGELOG.md has one, else its base version's", t => {
  const long = `- **Fix** (#1). ${'x'.repeat(releaseBodyLimit - distAllowance)}`
  const own = repository({}, `# Changelog\n\n## v0.4.0-beta.1\n\n### Fixes\n\n${long}\n\n## v0.4.0\n\n- Short.\n`)
  t.after(() => rmSync(own, {recursive: true, force: true}))
  assert.equal(changelogReport(own, {version: '0.4.0-beta.1'}).status, 'fail')
  assert.equal(changelogReport(own, {version: '0.4.0'}).status, 'pass')
  const base = repository({}, `# Changelog\n\n## v0.4.0\n\n### Fixes\n\n${long}\n`)
  t.after(() => rmSync(base, {recursive: true, force: true}))
  assert.equal(changelogReport(base, {version: '0.4.0-beta.1'}).status, 'fail')
})

test("a code fence that never closes doesn't carry a version's notes into older releases", () => {
  const text = ['## v0.3.2', '', '- **Fix** (#1).', '  ```sh', '', '## v0.3.1', '', '- Old.'].join('\n')
  assert.equal(versionNotes(text, '0.3.2')?.notes, '- **Fix** (#1).\n  ```sh')
  assert.equal(versionNotes(text, '0.3.1')?.notes, '- Old.')
  // Nor pair with a fence in an older release and hide its heading.
  const paired = ['## v0.3.2', '- x', '```', '## v0.3.1', '- Old.', '```sh', 'y', '```'].join('\n')
  assert.equal(versionNotes(paired, '0.3.2')?.notes, '- x\n```')
  assert.equal(versionNotes(paired, '0.3.1')?.notes, '- Old.\n```sh\ny\n```')
})

const setVersion = (root: string, version: string) =>
  writeFileSync(join(root, 'Cargo.toml'), `[workspace]\nmembers = []\n\n[workspace.package]\nversion = "${version}"\n`)

/** A Git repository at release version `version` whose first commit has `fragments`; returns it and that commit. */
function releaseRepository(version: string, fragments: Record<string, string>) {
  const root = repository(fragments)
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=Tools', '-c', 'user.email=tools@example.com', '-c', 'commit.gpgsign=false', ...args], {
      cwd: root,
      encoding: 'utf8',
    }).trim()
  setVersion(root, version)
  git('init', '--quiet')
  git('add', '.')
  git('commit', '--quiet', '-m', 'Base')
  return {root, base: git('rev-parse', 'HEAD'), git}
}

const releaseGate = async (root: string, base: string) =>
  (await checkReport(root, {only: ['release-fragments'], since: base})).gates.find(gate => gate.gate === 'release-fragments')

test('a release that folded every fragment passes the release-fragments gate', async t => {
  const {root, base} = releaseRepository('0.3.1', {'7.md': fragment('fixes', '- **Fix** (#7).')})
  t.after(() => rmSync(root, {recursive: true, force: true}))
  setVersion(root, '0.3.2')
  releaseFragments(root, '0.3.2')
  assert.equal((await releaseGate(root, base))?.status, 'pass')
})

test('a release with a fragment merged after its bump fails, naming the fragment and the bump to rerun', async t => {
  const {root, base} = releaseRepository('0.3.1', {'7.md': fragment('fixes', '- **Fix** (#7).')})
  t.after(() => rmSync(root, {recursive: true, force: true}))
  setVersion(root, '0.3.2')
  releaseFragments(root, '0.3.2')
  writeFileSync(join(root, 'changelog.d/8.md'), fragment('fixes', '- **Late fix** (#8).'))
  writeFileSync(join(root, 'changelog.d/late-kit.md'), fragment('kit', '- **Late kit** (#9).'))
  const report = await checkReport(root, {only: ['release-fragments'], since: base})
  assert.equal(report.status, 'fail')
  const problems = report.failures[0]?.problems ?? []
  assert.deepEqual(
    problems.map(problem => problem.file),
    ['changelog.d/8.md', 'changelog.d/late-kit.md'],
  )
  assert.match(
    problems[0]?.message ?? '',
    /releases 0\.3\.2 \(from 0\.3\.1\).*npm run tools -- version 0\.3\.2 again on the release branch/u,
  )
})

test('a change that keeps the release version passes the release-fragments gate with its fragments', async t => {
  const {root, base} = releaseRepository('0.3.1', {'7.md': fragment('fixes', '- **Fix** (#7).')})
  t.after(() => rmSync(root, {recursive: true, force: true}))
  writeFileSync(join(root, 'changelog.d/8.md'), fragment('fixes', '- **Another fix** (#8).'))
  const gate = await releaseGate(root, base)
  assert.equal(gate?.status, 'skip')
  assert.equal(gate.note, 'not a release: the release version is unchanged')
})

test('pull request fragment coverage treats root fragments and rollups like the hosted check', () => {
  const changed = {path: 'changelog.d/98.md', status: 'modified'}
  assert.ok(hasPullRequestFragment([changed]))
  assert.ok(hasPullRequestFragment([{...changed, status: 'added'}]))
  assert.ok(hasPullRequestFragment([{...changed, status: 'type changed'}]))
  assert.ok(!hasPullRequestFragment([{...changed, path: 'changelog.d/README.md'}]))
  assert.ok(!hasPullRequestFragment([{...changed, path: 'changelog.d/nested/98.md'}]))
  const removed = {...changed, status: 'deleted'}
  assert.ok(!hasPullRequestFragment([removed]))
  assert.ok(hasPullRequestFragment([removed, {path: 'CHANGELOG.md', status: 'modified'}]))
})

test('preflight checks what the branch would push against the selected base', async t => {
  const {root, base, git} = releaseRepository('0.3.1', {})
  t.after(() => rmSync(root, {recursive: true, force: true}))
  writeFileSync(join(root, 'changelog.d/41.md'), fragment('fixes', '- Upstream fix.'))
  git('add', '.')
  git('commit', '--quiet', '-m', 'Upstream fragment')
  const upstream = git('rev-parse', 'HEAD')

  writeFileSync(join(root, 'changelog.d/README.md'), '# Edited instructions')
  git('commit', '--quiet', '-am', 'Change contributor instructions')
  writeFileSync(join(root, 'changelog.d/42.md'), fragment('fixes', '- A local fragment.'))
  git('add', 'changelog.d/42.md')

  const options = {only: ['changelog'], fast: true}
  const withOldBase = await checkReport(root, {...options, since: base})
  assert.deepEqual(withOldBase.preflight?.warnings, [])
  const withUpstreamBase = await checkReport(root, {...options, since: upstream})
  assert.equal(withUpstreamBase.preflight?.base?.commit, upstream)
  assert.equal(withUpstreamBase.preflight.committedFiles, 1)
  assert.match(withUpstreamBase.preflight.warnings[0] ?? '', /committed diff has no changelog fragment/u)
  git('commit', '--quiet', '-m', 'Add branch fragment')
  assert.deepEqual((await checkReport(root, {...options, since: upstream})).preflight?.warnings, [])
})

test('preflight distinguishes a failed committed diff from an empty one', t => {
  const {root, base} = releaseRepository('0.3.1', {})
  t.after(() => rmSync(root, {recursive: true, force: true}))
  const comparison = {ref: 'base', commit: base, reason: '--since'}
  assert.deepEqual(preflightReport(root, comparison, []).warnings, [])
  assert.equal(preflightReport(root, comparison, []).committedFiles, 0)
  const failed = preflightReport(root, {...comparison, commit: 'missing-commit'}, [])
  assert.equal(failed.committedFiles, null)
  assert.match(failed.warnings[0] ?? '', /committed diff could not be checked/u)
})

test('preflight exposes dependency skips and their exact follow-up commands without running a build', async t => {
  const {root, git} = releaseRepository('0.3.1', {})
  t.after(() => rmSync(root, {recursive: true, force: true}))
  writeFileSync(join(root, 'package.json'), JSON.stringify({workspaces: ['app', 'lib']}))
  mkdirSync(join(root, 'lib/src'), {recursive: true})
  writeFileSync(join(root, 'lib/package.json'), JSON.stringify({name: 'lib', scripts: {build: 'exit 99'}}))
  writeFileSync(join(root, 'lib/src/index.ts'), 'export const id = 1')
  mkdirSync(join(root, 'app/src'), {recursive: true})
  writeFileSync(
    join(root, 'app/package.json'),
    JSON.stringify({name: 'app', dependencies: {lib: '*'}, scripts: {build: 'exit 99', typecheck: 'exit 99'}}),
  )
  writeFileSync(join(root, 'app/src/index.ts'), 'import {id} from "lib"')
  git('add', '.')
  git('commit', '--quiet', '-m', 'Set up workspaces')
  const base = git('rev-parse', 'HEAD')
  writeFileSync(join(root, 'app/src/index.ts'), 'import {id} from "lib"\nexport {id}')
  const report = await checkReport(root, {fast: true, since: base, only: ['lint', 'typecheck']})
  assert.equal(report.status, 'pass')
  assert.equal(existsSync(join(root, 'lib/dist')), false)
  assert.deepEqual(report.preflight?.warnings, [])
  assert.deepEqual(
    report.preflight.waiting,
    ['typecheck', 'lint'].map(gate => ({
      gate,
      workspace: 'app',
      build: 'npm run tools -- build app',
      recheck: `npm run tools -- check --fast --only ${gate} --since ${base}`,
    })),
  )
})
