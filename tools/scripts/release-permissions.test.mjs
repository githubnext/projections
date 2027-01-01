import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import test from 'node:test'
import {problems, workflow} from './release-permissions.mjs'
import {read} from './workflow-permissions.mjs'

const release = await readFile(new URL(`../../${workflow}`, import.meta.url), 'utf8')

/** release.yml with build-local-artifacts' permissions block replaced by `replacement` lines. */
const withBuildPermissions = replacement =>
  release.replace(/(\n {2}build-local-artifacts:\n(?:.*\n)*?) {4}permissions:\n(?: {6}.*\n)+/u, (_, head) => `${head}${replacement}`)

test('the generated release workflow passes', () => {
  assert.deepEqual(problems(release), [])
  assert.deepEqual(read(release).jobs['build-local-artifacts'], {
    attestations: 'write',
    contents: 'read',
    'id-token': 'write',
  })
})

test('build-local-artifacts without its own block fails, as with github-attestations off', () => {
  const found = problems(withBuildPermissions(''))
  assert.equal(found.length, 1)
  assert.match(found[0], /^build-local-artifacts: no permissions block/u)
})

test('build-local-artifacts with contents other than read fails', () => {
  for (const level of ['write', 'none']) {
    const found = problems(
      withBuildPermissions(`    permissions:\n      "attestations": "write"\n      "contents": "${level}"\n      "id-token": "write"\n`),
    )
    assert.ok(
      found.some(problem => problem.startsWith('build-local-artifacts: contents')),
      found.join('\n'),
    )
  }
  assert.notDeepEqual(problems(withBuildPermissions('    permissions:\n      "attestations": "write"\n')), [])
  assert.notDeepEqual(problems(withBuildPermissions('    permissions: write-all\n')), [])
})

test('build-local-artifacts with a scope it does not have today fails', () => {
  const found = problems(
    withBuildPermissions(
      '    permissions:\n      "attestations": "write"\n      "contents": "read"\n      "id-token": "write"\n      "packages": "write"\n',
    ),
  )
  assert.deepEqual(found, ['build-local-artifacts: packages: write (from its own block) is wider than none'])
})

test('a wider top-level token fails for the jobs that inherit it', () => {
  const found = problems(
    release.replace(/^permissions:\n {2}"contents": "write"\n/mu, 'permissions:\n  "contents": "write"\n  "packages": "write"\n'),
  )
  assert.deepEqual(
    found.map(problem => problem.split(':')[0]),
    ['plan', 'build-global-artifacts', 'host', 'announce'],
  )
  assert.notDeepEqual(problems(release.replace(/^permissions:\n {2}"contents": "write"\n/mu, '')), [])
})

test('a job dist renamed or dropped fails', () => {
  assert.deepEqual(problems(release.replace(/^ {2}host:$/mu, '  hosting:')), [
    'host: no such job; if dist renamed it, update the ceilings in tools/scripts/release-permissions.mjs',
  ])
})

test('inline and flow-style permissions are read', () => {
  const text = 'permissions: read-all\njobs:\n  plan:\n    permissions: {contents: read, "id-token": write}\n  host:\n    permissions: {}\n'
  const {top, jobs} = read(text)
  assert.equal(top.contents, 'read')
  assert.deepEqual(jobs.plan, {contents: 'read', 'id-token': 'write'})
  assert.deepEqual(jobs.host, {})
  assert.throws(() => read('jobs:\n  plan:\n    permissions: read\n'), /unrecognized permissions/u)
})

test('quoted permissions keys are read', () => {
  const found = problems(release.replace(/^ {2}host:\n/mu, '  host:\n    "permissions": write-all\n'))
  assert.ok(found.includes('host: packages: write (from its own block) is wider than none'), found.join('\n'))
  assert.ok(
    found.every(problem => problem.startsWith('host: ')),
    found.join('\n'),
  )
  assert.deepEqual(read('"permissions":\n  "contents": "read"\njobs:\n  \'plan\':\n    \'permissions\': {}\n'), {
    top: {contents: 'read'},
    jobs: {plan: {}},
  })
})

test('a job header with a comment starts a new job', () => {
  const helper = withBuildPermissions('').replace(
    /^ {2}build-global-artifacts:$/mu,
    '  helper: # comment\n    permissions:\n      "contents": "read"\n  build-global-artifacts:',
  )
  assert.match(problems(helper).join('\n'), /^build-local-artifacts: no permissions block/mu)
})

test('a job header or job line it cannot read fails rather than being skipped', () => {
  assert.throws(() => read('jobs:\n  plan: {}\n'), /unrecognized job line/u)
  assert.throws(() => read('jobs:\n  plan:\n    runs-on: x\n   oops:\n'), /unrecognized job line/u)
  assert.throws(() => read('jobs:\n  plan:\n    - permissions\n'), /unrecognized job line/u)
})

test('an escaped or merge key fails rather than being misread', () => {
  const escaped = release.replace(/^ {2}host:\n/mu, '  host:\n    "permissio\\u006es": write-all\n')
  assert.throws(() => problems(escaped), /escaped key/u)
  assert.throws(() => read('jobs:\n  plan:\n    <<: *base\n'), /merge key/u)
})

test('a job or job key at another indent fails rather than being read as nested', () => {
  const lines = release.split('\n')
  const start = lines.indexOf('  host:')
  const end = lines.findIndex((line, index) => index > start && /^ {2}\S/u.test(line))
  const reindented = [
    ...lines.slice(0, start + 1),
    '      permissions: write-all',
    ...lines.slice(start + 1, end).map(line => (line.trim() === '' ? line : `  ${line}`)),
    ...lines.slice(end),
  ].join('\n')
  assert.throws(() => problems(reindented), /is indented 6 spaces, not 4/u)
  assert.throws(() => read('jobs:\n    plan:\n      permissions: write-all\n'), /is indented 4 spaces, not 2/u)
})
