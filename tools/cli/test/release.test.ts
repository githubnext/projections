import assert from 'node:assert/strict'
import {execFileSync, spawnSync} from 'node:child_process'
import {mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {dirname, join} from 'node:path'
import test from 'node:test'
import {table, tagVersion} from '../src/lib/release.ts'
import {setReleaseVersion} from '../src/lib/release-bump.ts'
import {versionProblems} from '../src/lib/release-check.ts'
import {versionReport} from '../src/commands/version.ts'
import {pushesReleaseBranches} from '../src/commands/version-at.ts'
import {UsageError} from '../src/commands/work/change-set.ts'
import {CreditError} from '../src/lib/changelog-credit.ts'
import {distAllowance, releaseBodyLimit} from '../src/lib/release-notes.ts'
import {isRecord, isString, optional, parseJson, recordOf, shape} from '../src/lib/guards.ts'
import type {CommitRun} from '../src/lib/last-known-good.ts'
import {notVersionBump} from '../src/lib/ci-release.ts'
import {releaseCommitProblems} from '../src/lib/release-commit.ts'
import {listReleaseAdvisories} from '../src/lib/release-advisories.ts'
import {approvalPending, checkProvenance, provenanceProblems} from '../../scripts/release-provenance.mjs'

const json = (value: unknown) => `${JSON.stringify(value, null, 2)}\n`

/** A Maven artifact's POM at 0.1.0 in the group `com.x`, with a `<parent>` and dependencies when given. */
const pom = (artifactId: string, parent = '', dependencies = '') =>
  `<?xml version="1.0"?>\n<project>\n  ${parent}\n  <groupId>com.x</groupId>\n  <artifactId>${artifactId}</artifactId>\n  <version>0.1.0</version>\n  ${dependencies}\n</project>\n`

/**
 * A workspace at 0.1.0: two released crates, npm workspaces, a Python SDK, a built-in's Python library, a .NET SDK and a
 * Java SDK in packages/, an example and a tool that never release.
 */
function repository(): string {
  const root = mkdtempSync(join(tmpdir(), 'tools-release-'))
  const files: Record<string, string> = {
    'Cargo.toml':
      '[workspace]\nmembers = ["packages/engine", "packages/sdk", "examples/demo"]\n\n[workspace.package]\nversion = "0.1.0"\nedition = "2024"\n',
    'packages/engine/Cargo.toml': '[package]\nname = "engine"\nversion.workspace = true\n',
    'packages/sdk/Cargo.toml':
      '[package]\nname = "sdk"\nversion.workspace = true\n\n[dependencies]\nengine = { path = "../engine", version = "0.1.0", default-features = false }\nserde = { version = "0.1.0" }\n',
    'examples/demo/Cargo.toml':
      '[package]\nname = "demo"\nversion = "0.0.0"\npublish = false\n\n[dependencies]\nsdk = { path = "../../packages/sdk" }\n',
    'Cargo.lock':
      '# generated\nversion = 4\n\n[[package]]\nname = "demo"\nversion = "0.0.0"\n\n[[package]]\nname = "engine"\nversion = "0.1.0"\n\n[[package]]\nname = "sdk"\nversion = "0.1.0"\ndependencies = [\n "engine",\n]\n\n[[package]]\nname = "serde"\nversion = "0.1.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n',
    'package.json': json({name: 'root', version: '0.0.0', private: true, workspaces: ['packages/js/*', 'tools/cli']}),
    '.deprecations.yaml': 'deprecations: []\n',
    'packages/js/core/package.json': json({name: '@x/core', version: '0.1.0', private: true, dependencies: {left: '^0.1.0'}}),
    'packages/js/sdk/package.json': json({name: '@x/sdk', version: '0.1.0', devDependencies: {'@x/core': '0.1.0'}}),
    'tools/cli/package.json': json({name: '@x/tools', version: '0.0.0', private: true, dependencies: {'@x/sdk': '0.1.0'}}),
    '.sdks/python.yaml': 'language: python\nmanifest: packages/py/pyproject.toml\n',
    '.sdks/go.yaml': 'language: go\nmanifest: packages/go/go.mod\n',
    'packages/py/pyproject.toml': '[build-system]\nrequires = ["setuptools>=61"]\n\n[project]\nname = "x-sdk"\nversion = "0.1.0"\n',
    '.built-ins/extractors/shop.yaml': 'parts:\n  extractors/shop:\n    library: [packages/py-shop/x_shop/schema]\n',
    'packages/py-shop/x_shop/schema/__init__.py': '',
    'packages/py-shop/pyproject.toml':
      '[project]\nname = "x-shop"\nversion = "0.1.0"\ndependencies = ["x-sdk==0.1.0", "requests==0.1.0"]\n',
    '.sdks/dotnet.yaml': 'language: dotnet\nmanifest: packages/cs/Directory.Build.props\n',
    'packages/cs/Directory.Build.props': '<Project>\n  <PropertyGroup>\n    <Version>0.1.0</Version>\n  </PropertyGroup>\n</Project>\n',
    '.sdks/elixir.yaml': 'language: elixir\nmanifest: packages/ex/mix.exs\n',
    'packages/ex/mix.exs':
      'defmodule X.MixProject do\n  use Mix.Project\n\n  @version "0.1.0"\n\n  def project, do: [version: @version]\nend\n',
    '.sdks/java.yaml': 'language: java\nroot: packages/java\nmanifest: packages/java/core/pom.xml\n',
    '.sdks/ruby.yaml': 'language: ruby\nmanifest: packages/rb/lib/x/version.rb\n',
    'packages/rb/lib/x/version.rb': 'module X\n  VERSION = "0.1.0"\nend\n',
    'packages/java/core/pom.xml': pom(
      'core',
      '<parent><groupId>org.parent</groupId><artifactId>p</artifactId><version>9</version></parent>',
    ),
    'packages/java/testing/pom.xml': pom(
      'testing',
      '',
      '<dependencies><dependency><groupId>com.x</groupId><artifactId>core</artifactId><version>0.1.0</version></dependency><dependency><groupId>org.other</groupId><artifactId>lib</artifactId><version>0.1.0</version></dependency></dependencies>',
    ),
    'packages/java/build/stale/pom.xml': pom('stale'),
    '.sdks/php.yaml': 'language: php\nmanifest: packages/php/composer.json\n',
    'packages/php/composer.json': json({name: 'x/sdk', version: '0.1.0', require: {php: '>=8.3'}}),
  }
  const lockPackages = Object.fromEntries(
    Object.entries(files)
      .filter(([file]) => file !== 'package.json' && file.endsWith('package.json'))
      .map(([file, text]) => {
        const {name, version, dependencies, devDependencies} = parseJson(
          text,
          shape({
            name: isString,
            version: isString,
            dependencies: optional(recordOf(isString)),
            devDependencies: optional(recordOf(isString)),
          }),
          file,
        )
        return [dirname(file), {name, version, ...(dependencies && {dependencies}), ...(devDependencies && {devDependencies})}]
      }),
  )
  files['package-lock.json'] = json({name: 'root', lockfileVersion: 3, packages: {'': {name: 'root'}, ...lockPackages}})
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, file)), {recursive: true})
    writeFileSync(join(root, file), text)
  }
  return root
}

const read = (root: string, file: string) => readFileSync(join(root, file), 'utf8')

test('a release tag names its version', () => {
  assert.equal(tagVersion('v0.1.0'), '0.1.0')
  assert.equal(tagVersion('v0.2.0-beta.1'), '0.2.0-beta.1')
  assert.equal(tagVersion('0.1.0'), undefined)
  assert.equal(tagVersion('v0'), undefined)
})

test('a TOML table is found by its literal name', () => {
  const text = '[a+b]\nx = 1\n[aab]\ny = 2\n[a\\b]\nz = 3\n[a.b]\nw = 4\n'
  assert.equal(table(text, 'a+b')?.body, '\nx = 1\n')
  assert.equal(table(text, 'a\\b')?.body, '\nz = 3\n')
  assert.equal(table(text, 'a.b')?.body, '\nw = 4\n')
  assert.equal(table(text, 'a*'), undefined)
})

test('setting the version changes every shipped manifest, their dependencies and both lockfiles, and nothing else', () => {
  const root = repository()
  try {
    assert.deepEqual(versionProblems(root, 'v0.1.0'), [])
    const changed = setReleaseVersion(root, '0.2.0')
    assert.deepEqual(changed.toSorted(), [
      'Cargo.lock',
      'Cargo.toml',
      'package-lock.json',
      'packages/cs/Directory.Build.props',
      'packages/ex/mix.exs',
      'packages/java/core/pom.xml',
      'packages/java/testing/pom.xml',
      'packages/js/core/package.json',
      'packages/js/sdk/package.json',
      'packages/php/composer.json',
      'packages/py-shop/pyproject.toml',
      'packages/py/pyproject.toml',
      'packages/rb/lib/x/version.rb',
      'packages/sdk/Cargo.toml',
      'tools/cli/package.json',
    ])
    assert.equal(read(root, 'packages/rb/lib/x/version.rb'), 'module X\n  VERSION = "0.2.0"\nend\n')
    assert.match(
      read(root, 'packages/java/core/pom.xml'),
      /<artifactId>p<\/artifactId><version>9<\/version>/u,
      "the parent's version is its own",
    )
    assert.match(read(root, 'packages/java/core/pom.xml'), /<artifactId>core<\/artifactId>\n {2}<version>0\.2\.0<\/version>/u)
    const testing = read(root, 'packages/java/testing/pom.xml')
    assert.match(testing, /<artifactId>testing<\/artifactId>\n {2}<version>0\.2\.0<\/version>/u)
    assert.match(testing, /<artifactId>core<\/artifactId><version>0\.2\.0<\/version>/u, 'a dependency on its own group releases with it')
    assert.match(testing, /<artifactId>lib<\/artifactId><version>0\.1\.0<\/version>/u, "another group's dependency keeps its version")
    assert.match(read(root, 'packages/java/build/stale/pom.xml'), /<version>0\.1\.0<\/version>/u, 'build output is never a manifest')
    assert.match(
      read(root, 'packages/py/pyproject.toml'),
      /requires = \["setuptools>=61"\]\n\n\[project\]\nname = "x-sdk"\nversion = "0\.2\.0"\n/u,
    )
    assert.equal(
      read(root, 'packages/py-shop/pyproject.toml'),
      '[project]\nname = "x-shop"\nversion = "0.2.0"\ndependencies = ["x-sdk==0.2.0", "requests==0.1.0"]\n',
      'a library requires the SDK at its own version; another package keeps its requirement',
    )
    assert.equal(
      read(root, 'packages/cs/Directory.Build.props'),
      '<Project>\n  <PropertyGroup>\n    <Version>0.2.0</Version>\n  </PropertyGroup>\n</Project>\n',
    )
    assert.equal(read(root, 'packages/php/composer.json'), json({name: 'x/sdk', version: '0.2.0', require: {php: '>=8.3'}}))
    assert.match(read(root, 'packages/ex/mix.exs'), /\n {2}@version "0\.2\.0"\n\n {2}def project, do: \[version: @version\]\n/u)
    assert.match(read(root, 'Cargo.toml'), /\[workspace\.package\]\nversion = "0\.2\.0"\n/u)
    assert.match(
      read(root, 'packages/sdk/Cargo.toml'),
      /engine = \{ path = "\.\.\/engine", version = "0\.2\.0", default-features = false \}/u,
    )
    assert.match(read(root, 'packages/sdk/Cargo.toml'), /serde = \{ version = "0\.1\.0" \}/u, 'registry dependencies keep theirs')
    const lock = read(root, 'Cargo.lock')
    assert.match(lock, /name = "engine"\nversion = "0\.2\.0"/u)
    assert.match(lock, /name = "demo"\nversion = "0\.0\.0"/u, 'examples are never released')
    assert.match(lock, /name = "serde"\nversion = "0\.1\.0"/u)
    assert.equal(
      read(root, 'packages/js/sdk/package.json'),
      json({name: '@x/sdk', version: '0.2.0', devDependencies: {'@x/core': '0.2.0'}}),
    )
    assert.equal(
      read(root, 'tools/cli/package.json'),
      json({name: '@x/tools', version: '0.0.0', private: true, dependencies: {'@x/sdk': '0.2.0'}}),
      'tools stay at 0.0.0 and depend on the new version',
    )
    assert.deepEqual(
      parseJson(read(root, 'package-lock.json'), shape({packages: recordOf(isRecord)}), 'package-lock.json').packages['packages/js/core'],
      {
        name: '@x/core',
        version: '0.2.0',
        dependencies: {left: '^0.1.0'},
      },
    )
    assert.deepEqual(versionProblems(root, 'v0.2.0'), [])
    assert.deepEqual(
      versionProblems(root, 'v0.1.0').map(problem => problem.message),
      ['The tag is v0.1.0, but the release version is 0.2.0'],
    )
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("setting the version moves the agent prompts' links pinned to the release's tag", () => {
  const root = repository()
  try {
    const base = 'https://github.com/githubnext/projections/blob/'
    mkdirSync(join(root, 'docs/agents'), {recursive: true})
    writeFileSync(
      join(root, 'docs/agents/explore.md'),
      `Install it: ${base}v0.1.0/docs/agents/install.md. See ${base}main/docs/setup/quick-start.md and ${base}v0.1.01/x.md.\n`,
    )
    assert.ok(setReleaseVersion(root, '0.2.0').includes('docs/agents/explore.md'))
    assert.equal(
      read(root, 'docs/agents/explore.md'),
      `Install it: ${base}v0.2.0/docs/agents/install.md. See ${base}main/docs/setup/quick-start.md and ${base}v0.1.01/x.md.\n`,
    )
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('a shipped manifest, dependency or lockfile that disagrees is a problem', () => {
  const root = repository()
  try {
    writeFileSync(
      join(root, 'packages/js/sdk/package.json'),
      json({name: '@x/sdk', version: '0.1.1', devDependencies: {'@x/core': '^0.1.0'}}),
    )
    writeFileSync(join(root, 'tools/cli/package.json'), json({name: '@x/tools', version: '0.1.0', dependencies: {'@x/sdk': '0.1.0'}}))
    writeFileSync(
      join(root, 'package.json'),
      json({name: 'root', version: '0.0.0', private: true, workspaces: ['packages/js/*', 'tools/cli'], devDependencies: {'@x/core': 42}}),
    )
    writeFileSync(
      join(root, 'Cargo.lock'),
      read(root, 'Cargo.lock').replace('name = "engine"\nversion = "0.1.0"', 'name = "engine"\nversion = "0.0.9"'),
    )
    writeFileSync(join(root, 'packages/py/pyproject.toml'), '[project]\nname = "x-sdk"\nversion = "0.0.9"\n')
    writeFileSync(
      join(root, 'packages/py-shop/pyproject.toml'),
      '[project]\nname = "x-shop"\nversion = "0.0.9"\ndependencies = ["x-sdk==0.0.8"]\n',
    )
    writeFileSync(join(root, 'packages/rb/lib/x/version.rb'), 'module X\n  VERSION = "0.0.9"\nend\n')
    writeFileSync(
      join(root, 'packages/cs/Directory.Build.props'),
      '<Project>\n  <PropertyGroup>\n    <Version>0.0.9</Version>\n  </PropertyGroup>\n</Project>\n',
    )
    writeFileSync(join(root, 'packages/ex/mix.exs'), read(root, 'packages/ex/mix.exs').replace('"0.1.0"', '"0.0.9"'))
    writeFileSync(
      join(root, 'packages/java/testing/pom.xml'),
      read(root, 'packages/java/testing/pom.xml')
        .replace('<version>0.1.0</version>\n', '<version>0.0.9</version>\n')
        .replace('<artifactId>core</artifactId><version>0.1.0', '<artifactId>core</artifactId><version>0.0.8'),
    )
    writeFileSync(join(root, 'packages/php/composer.json'), json({name: 'x/sdk', version: '0.0.9'}))
    const messages = versionProblems(root).map(problem => `${problem.file}: ${problem.message}`)
    assert.deepEqual(messages, [
      'Cargo.lock: Cargo.lock has engine 0.0.9, not 0.1.0: run cargo update --workspace',
      'packages/py/pyproject.toml: The Python package is 0.0.9, not the release version 0.1.0: set [project] version',
      'packages/py-shop/pyproject.toml: The Python package is 0.0.9, not the release version 0.1.0: set [project] version',
      'packages/py-shop/pyproject.toml: The Python package requires x-sdk==0.0.8, which releases with it at 0.1.0',
      'packages/cs/Directory.Build.props: The .NET packages are 0.0.9, not the release version 0.1.0: set <Version>',
      'packages/php/composer.json: The Composer package is 0.0.9, not the release version 0.1.0: set "version"',
      'packages/ex/mix.exs: The Hex package is 0.0.9, not the release version 0.1.0: set @version',
      'packages/rb/lib/x/version.rb: The Ruby gem is 0.0.9, not the release version 0.1.0: set VERSION',
      'packages/java/testing/pom.xml: The Maven artifact is 0.0.9, not the release version 0.1.0: set its <version>',
      'packages/java/testing/pom.xml: The Maven artifact depends on core 0.0.8, which releases with it at 0.1.0',
      'packages/js/sdk/package.json: @x/sdk is 0.1.1, not the release version 0.1.0',
      'tools/cli/package.json: @x/tools is outside packages/, so it is never released: it stays at 0.0.0',
      'tools/cli/package.json: @x/tools is outside packages/, so it is never released: set "private": true',
      'package.json: root depends on @x/core 42; workspaces depend on each other at their exact version, 0.1.0',
      'packages/js/sdk/package.json: @x/sdk depends on @x/core ^0.1.0; workspaces depend on each other at their exact version, 0.1.0',
      'tools/cli/package.json: @x/tools depends on @x/sdk 0.1.0; workspaces depend on each other at their exact version, 0.1.1',
      'package-lock.json: package-lock.json records @x/sdk (packages/js/sdk) at another version or with other workspace dependencies: run npm install --package-lock-only',
      'package-lock.json: package-lock.json records @x/tools (tools/cli) at another version or with other workspace dependencies: run npm install --package-lock-only',
    ])
    writeFileSync(join(root, 'packages/rb/lib/x/version.rb'), 'module X\nend\n')
    assert.ok(
      versionProblems(root).some(
        problem =>
          problem.file === 'packages/rb/lib/x/version.rb' &&
          problem.message === 'The Ruby gem is unversioned, not the release version 0.1.0: set VERSION',
      ),
    )
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("credit that can't be resolved stops the release bump before it changes anything", () => {
  const root = repository()
  try {
    writeFileSync(join(root, 'CHANGELOG.md'), '# Changelog\n')
    mkdirSync(join(root, 'changelog.d'))
    writeFileSync(join(root, 'changelog.d/credit.json'), JSON.stringify({team: [], agents: []}))
    writeFileSync(join(root, 'changelog.d/2.md'), '---\nsection: fixes\n---\n\n- **Fix** (#2).\n')
    const cargo = read(root, 'Cargo.toml')
    assert.throws(
      () =>
        versionReport(root, {
          set: '0.2.0',
          lookup: () => {
            throw new CreditError(["#2 isn't a pull request in owner/repo"])
          },
        }),
      (error: unknown) =>
        error instanceof UsageError && error.message.includes("#2 isn't a pull request") && (error.hint ?? '').includes('--offline'),
    )
    assert.equal(read(root, 'Cargo.toml'), cargo)
    assert.equal(read(root, 'CHANGELOG.md'), '# Changelog\n')
    assert.match(read(root, 'changelog.d/2.md'), /\*\*Fix\*\*/u)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('the release bump fails when its notes would be too long for a GitHub release', () => {
  const root = repository()
  try {
    writeFileSync(join(root, 'CHANGELOG.md'), '# Changelog\n')
    mkdirSync(join(root, 'changelog.d'))
    writeFileSync(
      join(root, 'changelog.d/2.md'),
      `---\nsection: fixes\n---\n\n- **Fix** (#2). ${'x'.repeat(releaseBodyLimit - distAllowance)}\n`,
    )
    const report = versionReport(root, {set: '0.2.0', offline: true})
    assert.equal(report.status, 'fail')
    assert.equal(report.problems.length, 1)
    assert.equal(report.problems[0]?.file, 'CHANGELOG.md')
    assert.match(report.problems[0].message, /GitHub release body would pass the 125,000 characters GitHub allows/u)
    assert.match(report.next[0] ?? '', /npm run tools -- changelog 0\.2\.0/u)
    // The bump itself went ahead: the notes are shortened in CHANGELOG.md.
    assert.match(read(root, 'CHANGELOG.md'), /^## v0\.2\.0$/mu)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('the release bump lists advisories since the previous release to weigh, never as a problem, and --offline skips it', () => {
  const root = repository()
  try {
    writeFileSync(join(root, 'CHANGELOG.md'), '# Changelog\n')
    const offline = versionReport(root, {set: '0.2.0', offline: true, advisories: () => assert.fail('an offline bump lists no advisories')})
    assert.equal(offline.advisories, undefined)
    const listing = {
      since: 'v0.1.0',
      findings: [
        {id: 'GHSA-25qv-j4h4-x525', ecosystem: 'npm', name: 'ws', version: '8.23.0', allowed: false, summary: 'DoS'},
        {id: 'RUSTSEC-2024-0436', ecosystem: 'crates.io', name: 'paste', version: '1.0.15', allowed: true, summary: 'Unmaintained'},
      ],
      due: [{ids: ['RUSTSEC-2020-0163'], revisit: '0.2.0', reason: 'Only the binary calls it', exit: 'A tokei release'}],
    }
    const listed: string[] = []
    const report = versionReport(root, {
      set: '0.2.0',
      lookup: () => new Map(),
      advisories: (_root, version) => {
        listed.push(version)
        return listing
      },
    })
    assert.deepEqual(listed, ['0.2.0'])
    assert.equal(report.status, 'pass')
    assert.deepEqual(report.advisories, listing)
    assert.match(report.next[0] ?? '', /1 unallowed advisories in dependencies changed since v0\.1\.0, 1 allowances due to revisit/u)
    // OSV out of reach: the allowances due, read locally, are still named.
    const unreachable = versionReport(root, {
      set: '0.2.0',
      lookup: () => new Map(),
      advisories: () => ({...listing, findings: [], error: 'OSV /querybatch answered 503'}),
    })
    assert.equal(unreachable.status, 'pass')
    assert.match(
      unreachable.next[0] ?? '',
      /Couldn't list advisories since v0\.1\.0 \(OSV \/querybatch answered 503\), and 1 allowances are due/u,
    )
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('the release listing runs the OSV scan since the newest release tag, and reports a scan that fails', () => {
  const root = mkdtempSync(join(tmpdir(), 'tools-release-advisories-'))
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=Tools', '-c', 'user.email=tools@example.com', '-c', 'commit.gpgsign=false', ...args], {cwd: root})
  const scanner = (body: string) => {
    mkdirSync(join(root, 'tools/scripts'), {recursive: true})
    writeFileSync(join(root, 'tools/scripts/osv-scan.mjs'), body)
  }
  try {
    git('init', '-q')
    git('commit', '-q', '--allow-empty', '-m', 'first')
    assert.equal(listReleaseAdvisories(root, '0.2.0'), undefined)
    git('tag', 'v0')
    git('tag', 'v0.1.0')
    git('commit', '-q', '--allow-empty', '-m', 'second')
    // A stand-in scan that echoes its arguments in a finding's summary.
    scanner(`console.log(JSON.stringify({
  findings: [{id: 'GHSA-1', ecosystem: 'npm', name: 'ws', version: '8.0.0', allowed: false, summary: process.argv.slice(2).join(' ')}],
  due: [{ids: ['RUSTSEC-1'], revisit: '0.2.0', reason: ['Only the binary calls it.', 'Nothing links it.'], exit: 'A release'}],
}))`)
    const listing = listReleaseAdvisories(root, '0.2.0')
    // The major tag v0 isn't a release.
    assert.equal(listing?.since, 'v0.1.0')
    assert.equal(listing.findings[0]?.summary, '--base v0.1.0 --warn --json --revisit 0.2.0')
    assert.deepEqual(listing.due, [
      {ids: ['RUSTSEC-1'], revisit: '0.2.0', reason: 'Only the binary calls it. Nothing links it.', exit: 'A release'},
    ])
    assert.equal(listing.error, undefined)
    scanner(`console.log(JSON.stringify({findings: 'none', due: []}))`)
    assert.match(listReleaseAdvisories(root, '0.2.0')?.error ?? '', /OSV scan/u)
    scanner(`process.stderr.write('offline'); process.exit(2)`)
    assert.match(listReleaseAdvisories(root, '0.2.0')?.error ?? '', /Command failed/u)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('a major release fails while its removal ledger still lists fields, naming each, and changes nothing', () => {
  const root = repository()
  try {
    writeFileSync(join(root, 'CHANGELOG.md'), '# Changelog\n')
    const ledger = {
      description: 'Fields a v0 schema keeps only for compatibility.',
      removals: [
        {
          schema: 'extraction/v0',
          pointer: '/$defs/volatile/properties/generated',
          replacement: 'The top-level `generated` list.',
          upgrade: 'Moves there.',
          decision: '0083',
        },
      ],
    }
    mkdirSync(join(root, 'packages/schemas'), {recursive: true})
    writeFileSync(join(root, 'packages/schemas/removed-in-v1.json'), json(ledger))
    const cargo = read(root, 'Cargo.toml')
    // A minor release before 1.0 doesn't replace any schema version.
    assert.deepEqual(versionProblems(root), [])
    assert.throws(
      () => versionReport(root, {set: '1.0.0', offline: true}),
      (error: unknown) =>
        error instanceof UsageError &&
        error.message.includes('packages/schemas/removed-in-v1.json:6') &&
        error.message.includes('extraction/v0 still has /$defs/volatile/properties/generated to remove'),
    )
    assert.equal(read(root, 'Cargo.toml'), cargo)
    // A major already set by hand fails the version check, listing the same entry.
    writeFileSync(join(root, 'Cargo.toml'), cargo.replace('version = "0.1.0"', 'version = "1.0.0-beta.1"'))
    assert.ok(
      versionProblems(root).some(
        problem => problem.file === 'packages/schemas/removed-in-v1.json' && problem.message.includes('1.0.0-beta.1 is a major release'),
      ),
    )
    // An empty ledger lets the major through.
    writeFileSync(join(root, 'packages/schemas/removed-in-v1.json'), json({...ledger, removals: []}))
    assert.ok(versionProblems(root).every(problem => problem.file !== 'packages/schemas/removed-in-v1.json'))
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

/** A repository whose removed-in-v1 ledger lists the same pointer for two schemas, and a way to check it at a version. */
function ledgerRepository() {
  const root = repository()
  const removal = (schema: string) => ({schema, pointer: '/$defs/hook', replacement: 'A stage.', upgrade: 'None.', decision: '0068'})
  const text = json({
    description: 'Fields a v0 schema keeps only for compatibility.',
    removals: [removal('conventions/v0'), removal('rules/v0')],
  })
  mkdirSync(join(root, 'packages/schemas'), {recursive: true})
  writeFileSync(join(root, 'packages/schemas/removed-in-v1.json'), text)
  const cargo = read(root, 'Cargo.toml')
  const ledgerLines = (version: string) => {
    writeFileSync(join(root, 'Cargo.toml'), cargo.replace('version = "0.1.0"', `version = "${version}"`))
    return versionProblems(root)
      .filter(problem => problem.file === 'packages/schemas/removed-in-v1.json')
      .map(problem => problem.line)
  }
  return {root, text, ledgerLines}
}

test("only a major's first release and its prereleases wait on the ledger", () => {
  const {root, ledgerLines} = ledgerRepository()
  try {
    for (const later of ['1.1.0', '1.0.1', '1.2.0-beta.1']) assert.deepEqual(ledgerLines(later), [], later)
    assert.equal(ledgerLines('1.0.0').length, 2)
    assert.equal(ledgerLines('1.0.0-rc.2').length, 2)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('a release fails while .deprecations.yaml has an entry due by it, its prereleases included, and changes nothing', () => {
  const root = repository()
  try {
    writeFileSync(join(root, 'CHANGELOG.md'), '# Changelog\n')
    writeFileSync(
      join(root, '.deprecations.yaml'),
      [
        'deprecations:',
        '  - id: old-flag',
        '    kind: flag',
        '    what: The `--old` flag.',
        '    replacement: "`--new`."',
        '    deprecated: 0.1.0',
        '    remove: 0.2.0',
        '    locations: [Cargo.toml]',
        '',
      ].join('\n'),
    )
    const cargo = read(root, 'Cargo.toml')
    assert.deepEqual(versionProblems(root), [])
    for (const version of ['0.2.0', '0.2.0-beta.1', '0.3.0']) {
      assert.throws(
        () => versionReport(root, {set: version, offline: true}),
        (error: unknown) => error instanceof UsageError && error.message.includes('.deprecations.yaml:2: old-flag must be gone by 0.2.0'),
        version,
      )
      assert.equal(read(root, 'Cargo.toml'), cargo, version)
    }
    // A version set by hand fails the version check, at the entry.
    writeFileSync(join(root, 'Cargo.toml'), cargo.replace('version = "0.1.0"', 'version = "0.2.0"'))
    assert.deepEqual(
      versionProblems(root)
        .filter(problem => problem.file === '.deprecations.yaml')
        .map(problem => problem.line),
      [2],
    )
    // A schedule that can't be read stops a release too, rather than letting it through.
    writeFileSync(join(root, 'Cargo.toml'), cargo)
    writeFileSync(join(root, '.deprecations.yaml'), read(root, '.deprecations.yaml').replace('remove: 0.2.0', 'remove: "0.2"'))
    assert.throws(
      () => versionReport(root, {set: '0.1.1', offline: true}),
      (error: unknown) => error instanceof UsageError && error.message.includes("0.1.1's scheduled removals can't be read"),
    )
    assert.equal(read(root, 'Cargo.toml'), cargo)
    // So does a missing one: a release can't tell what it would ship.
    rmSync(join(root, '.deprecations.yaml'))
    assert.ok(versionProblems(root).some(problem => problem.file === '.deprecations.yaml' && problem.message.includes('is missing')))
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('entries that share a pointer are each reported at their own line', () => {
  const {root, text, ledgerLines} = ledgerRepository()
  try {
    const pointerLines = text.split('\n').flatMap((line, index) => (line.includes('"pointer"') ? [index + 1] : []))
    assert.equal(new Set(pointerLines).size, 2)
    assert.deepEqual(ledgerLines('1.0.0'), pointerLines)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('pending removals are reported at their own entries when the removed list comes first', () => {
  const root = repository()
  try {
    const removal = (schema: string) => ({schema, pointer: '/$defs/hook', replacement: 'A stage.', decision: '0068'})
    const text = json({
      description: 'Fields a v0 schema keeps only for compatibility.',
      removed: [removal('conventions/v0'), removal('rules/v0')],
      removals: [{...removal('rules/v0'), upgrade: 'None.'}],
    })
    mkdirSync(join(root, 'packages/schemas'), {recursive: true})
    writeFileSync(join(root, 'packages/schemas/removed-in-v1.json'), text)
    writeFileSync(join(root, 'Cargo.toml'), read(root, 'Cargo.toml').replace('version = "0.1.0"', 'version = "1.0.0"'))
    const lines = versionProblems(root)
      .filter(problem => problem.file === 'packages/schemas/removed-in-v1.json')
      .map(problem => problem.line)
    const pointerLines = text.split('\n').flatMap((line, index) => (line.includes('"pointer"') ? [index + 1] : []))
    // The pending entry is the last pointer in the file, after the two done ones.
    assert.deepEqual(lines, [pointerLines.at(-1)])
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

const provenance = {
  tag: 'v0.4.0',
  commit: 'a'.repeat(40),
  branches: [
    {name: 'main', status: 'ahead'},
    {name: 'release/0.4', status: 'diverged'},
  ],
  deployments: [{ref: 'v0.4.0', sha: 'a'.repeat(40), state: 'success'}],
}

test("a release tag's commit is acted on only when a branch holds it and its release deployment succeeded", () => {
  assert.deepEqual(provenanceProblems(provenance), [])
  assert.deepEqual(provenanceProblems({...provenance, branches: [{name: 'main', status: 'identical'}]}), [])
  assert.deepEqual(
    provenanceProblems({
      ...provenance,
      branches: [
        {name: 'main', status: 'diverged'},
        {name: 'release/0.4', status: 'ahead'},
      ],
    }),
    [],
  )
  const offBranch = provenanceProblems({
    ...provenance,
    branches: [
      {name: 'main', status: 'behind'},
      {name: 'release/0.4', status: 'diverged'},
    ],
  })
  assert.equal(offBranch.length, 1)
  assert.match(offBranch.join('\n'), /isn't on main, release\/0\.4/u)
})

test('only a successful release deployment of the same tag at the same commit approves it', () => {
  for (const deployment of [
    {ref: 'v0.4.0', sha: 'a'.repeat(40), state: 'failure'},
    {ref: 'v0.4.0', sha: 'a'.repeat(40), state: undefined},
    {ref: 'v0.3.9', sha: 'a'.repeat(40), state: 'success'},
    {ref: 'v0.4.0', sha: 'b'.repeat(40), state: 'success'},
  ]) {
    const problems = provenanceProblems({...provenance, deployments: [deployment]})
    assert.equal(problems.length, 1, JSON.stringify(deployment))
    assert.match(problems.join('\n'), /never approved/u)
  }
  assert.equal(provenanceProblems({...provenance, deployments: []}).length, 1)
})

test("a release deployment of the tag that hasn't finished, or has no status yet, is waited on, and a finished one isn't", () => {
  const waiting = {...provenance, deployments: [{ref: 'v0.4.0', sha: 'a'.repeat(40), state: 'in_progress'}]}
  assert.equal(approvalPending(waiting), true)
  assert.equal(approvalPending({...provenance, deployments: [{ref: 'v0.4.0', sha: 'a'.repeat(40), state: undefined}]}), true)
  assert.equal(approvalPending({...provenance, deployments: [{ref: 'v0.3.9', sha: 'a'.repeat(40), state: 'in_progress'}]}), false)
  assert.equal(approvalPending(provenance), false)
  assert.equal(approvalPending({...provenance, deployments: [{ref: 'v0.4.0', sha: 'a'.repeat(40), state: 'failure'}]}), false)
})

/**
 * A fake of the GitHub API paths release-provenance.mjs reads for v0.4.0 at `commit`: main holds it, release/0.4 doesn't,
 * and deployment 7's newest status is each of `states` in turn, one per read (the last one repeating).
 */
function provenanceApi(states: (string | undefined)[], {failing}: {failing?: string} = {}) {
  const commit = 'a'.repeat(40)
  const paths: string[] = []
  let statusReads = 0
  const answer = (path: string): unknown => {
    if (path === failing) throw new Error(`GET ${path} failed with HTTP 502`)
    if (path === 'commits/v0.4.0') return {sha: commit}
    if (path === '') return {default_branch: 'main'}
    if (path === 'git/matching-refs/heads/release/') return [{ref: 'refs/heads/release/0.4'}]
    if (path === `compare/${commit}...main`) return {status: 'ahead'}
    if (path === `compare/${commit}...release%2F0.4`) return {status: 'diverged'}
    if (path === `deployments?environment=release&sha=${commit}&per_page=100`) return [{id: 7, ref: 'v0.4.0', sha: commit}]
    if (path === 'deployments/7/statuses?per_page=1') {
      const state = states[Math.min(statusReads++, states.length - 1)]
      return state === undefined ? [] : [{state}]
    }
    throw new Error(`Unexpected path ${path}`)
  }
  const api = (path: string): Promise<unknown> => {
    paths.push(path)
    try {
      return Promise.resolve(answer(path))
    } catch (error) {
      return Promise.reject(error instanceof Error ? error : new Error(String(error)))
    }
  }
  return {api, paths}
}

/** A wait that records how long it was asked to wait, and a log that records each line. */
function provenanceRecorder() {
  const waits: number[] = []
  const logged: string[] = []
  const wait = (milliseconds: number) => {
    waits.push(milliseconds)
    return Promise.resolve()
  }
  const log = (line: string) => {
    logged.push(line)
  }
  return {waits, logged, wait, log}
}

test("the provenance check reads the tag's commit, its branches and its release deployment's newest status", async () => {
  const {api, paths} = provenanceApi(['success'])
  const {waits, wait, log} = provenanceRecorder()
  const {facts, problems} = await checkProvenance('v0.4.0', {api, wait, log})
  assert.deepEqual(problems, [])
  assert.deepEqual(facts.branches, [
    {name: 'main', status: 'ahead'},
    {name: 'release/0.4', status: 'diverged'},
  ])
  assert.deepEqual(facts.deployments, [{ref: 'v0.4.0', sha: 'a'.repeat(40), state: 'success'}])
  assert.deepEqual(waits, [])
  assert.equal(paths.filter(path => path.startsWith('deployments/7/statuses')).length, 1)
})

test('the provenance check reads an unfinished release deployment again until it succeeds, and gives up on one that never finishes', async () => {
  const succeeding = provenanceRecorder()
  const done = await checkProvenance('v0.4.0', {
    api: provenanceApi([undefined, 'in_progress', 'success']).api,
    wait: succeeding.wait,
    log: succeeding.log,
  })
  assert.deepEqual(done.problems, [])
  assert.equal(succeeding.waits.length, 2)
  assert.equal(succeeding.logged.length, 2)
  const stuck = provenanceRecorder()
  const never = await checkProvenance('v0.4.0', {api: provenanceApi(['in_progress']).api, wait: stuck.wait, log: stuck.log})
  assert.match(never.problems.join('\n'), /never approved/u)
  assert.ok(stuck.waits.length > 0)
})

test('the provenance check fails when the API does', async () => {
  const {wait, log} = provenanceRecorder()
  const {api} = provenanceApi(['success'], {failing: 'git/matching-refs/heads/release/'})
  await assert.rejects(checkProvenance('v0.4.0', {api, wait, log}), /HTTP 502/u)
})

/** Runs git in `root` as a test author, returning its trimmed output. */
function gitIn(root: string, ...args: string[]): string {
  const result = spawnSync('git', ['-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', ...args], {
    cwd: root,
    encoding: 'utf8',
  })
  assert.equal(result.status, 0, result.stderr)
  return result.stdout.trim()
}

/** The release fixture as a git repository: a cut with one fragment on origin/main, then a later commit with another. */
function releaseHistory(): {root: string; cut: string} {
  const root = repository()
  writeFileSync(join(root, 'CHANGELOG.md'), '# Changelog\n')
  mkdirSync(join(root, 'changelog.d'))
  writeFileSync(join(root, 'changelog.d/2.md'), '---\nsection: fixes\n---\n\n- **Fix** (#2).\n')
  writeFileSync(join(root, 'changelog.d/credit.json'), JSON.stringify({team: [], agents: []}))
  gitIn(root, 'init', '--quiet', '--initial-branch=main')
  gitIn(root, 'add', '-A')
  gitIn(root, 'commit', '--quiet', '-m', 'cut')
  const cut = gitIn(root, 'rev-parse', 'HEAD')
  writeFileSync(join(root, 'changelog.d/3.md'), '---\nsection: fixes\ncredit: none\n---\n\n- **Later**.\n')
  gitIn(root, 'add', '-A')
  gitIn(root, 'commit', '--quiet', '-m', 'merged after the cut')
  gitIn(root, 'update-ref', 'refs/remotes/origin/main', 'HEAD')
  return {root, cut}
}

/** Every pull request merged, by someone outside the team. */
const merged = (numbers: readonly number[]) =>
  new Map(numbers.map(number => [number, {number, merged: true, author: {login: 'someone', bot: false}, coAuthors: []}]))

const fullRun = (id: number, conclusion = 'success'): CommitRun => ({
  id,
  event: 'schedule',
  status: 'completed',
  full: true,
  jobs: [
    {name: 'changes', conclusion: 'success'},
    {name: 'windows (0)', conclusion},
  ],
})

test('--at prepares the release on a new branch at a known good commit, folding only the fragments it holds', () => {
  const {root, cut} = releaseHistory()
  try {
    const asked: string[] = []
    const report = versionReport(root, {
      set: '0.2.0',
      at: cut,
      lookup: merged,
      advisories: () => undefined,
      runs: commit => {
        asked.push(commit)
        return [fullRun(7)]
      },
    })
    assert.deepEqual(asked, [cut])
    assert.deepEqual(report.at, {commit: cut, branch: 'release/0.2.0', runs: [7]})
    assert.equal(gitIn(root, 'branch', '--show-current'), 'release/0.2.0')
    assert.equal(gitIn(root, 'rev-parse', 'HEAD'), cut)
    assert.match(read(root, 'CHANGELOG.md'), /\*\*Fix\*\*/u)
    // The fragment merged after the cut isn't on the branch, so it waits for the next release.
    assert.doesNotMatch(read(root, 'CHANGELOG.md'), /\*\*Later\*\*/u)
    assert.match(read(root, 'Cargo.toml'), /version = "0\.2\.0"/u)
    // The fixture's cut has no ci.yml that runs on release branches, so its full run is started by hand.
    assert.deepEqual(report.next.slice(-2), [
      'git push -u origin release/0.2.0',
      "gh workflow run ci.yml --ref release/0.2.0  # the cut's ci.yml doesn't run on release-branch pushes: start its full run",
    ])
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("--at reads whether the cut's CI runs on a release branch push from its workflow's push trigger", () => {
  assert.equal(pushesReleaseBranches('on:\n  push:\n    branches: [main, release/*]\n'), true)
  assert.equal(pushesReleaseBranches('on:\n  push:\n    branches:\n      - main\n      - release/*\n'), true)
  // A comment, another trigger's branches, or a workflow that isn't YAML doesn't count.
  assert.equal(pushesReleaseBranches('on:\n  push:\n    # branches: [release/*]\n    branches: [main]\n'), false)
  assert.equal(pushesReleaseBranches('on:\n  pull_request:\n    branches: [release/*]\n  push:\n    branches: [main]\n'), false)
  assert.equal(pushesReleaseBranches('on: [push'), false)
})

test('--at refuses a commit with a failed run, or none that passed, and changes nothing', () => {
  const {root, cut} = releaseHistory()
  try {
    const head = gitIn(root, 'rev-parse', 'HEAD')
    for (const runs of [[fullRun(7), fullRun(8, 'failure')], []]) {
      assert.throws(
        () => versionReport(root, {set: '0.2.0', at: cut, lookup: merged, runs: () => runs}),
        (error: unknown) => error instanceof UsageError && error.message.includes("isn't known good"),
      )
    }
    assert.equal(gitIn(root, 'rev-parse', 'HEAD'), head)
    assert.equal(gitIn(root, 'branch', '--list', 'release/*'), '')
    assert.match(read(root, 'Cargo.toml'), /version = "0\.1\.0"/u)
    // A stop after the branch is made, such as credit that can't be resolved, puts the checkout back.
    assert.throws(
      () =>
        versionReport(root, {
          set: '0.2.0',
          at: cut,
          lookup: () => {
            throw new CreditError(["#2 isn't a pull request in owner/repo"])
          },
          runs: () => [fullRun(7)],
        }),
      (error: unknown) => error instanceof UsageError && error.message.includes("isn't a pull request"),
    )
    assert.equal(gitIn(root, 'branch', '--show-current'), 'main')
    assert.equal(gitIn(root, 'branch', '--list', 'release/*'), '')
    assert.throws(
      () => versionReport(root, {set: '0.2.0', at: cut, offline: true}),
      (error: unknown) => error instanceof UsageError && error.message.includes('--offline'),
    )
    // A cut already at the version has no bump to make.
    assert.throws(
      () => versionReport(root, {set: '0.1.0', at: cut, lookup: merged, runs: () => [fullRun(7)]}),
      (error: unknown) => error instanceof UsageError && error.message.includes('is already at 0.1.0'),
    )
    assert.equal(gitIn(root, 'branch', '--list', 'release/*'), '')
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("the bump sets the VERSION the Ruby SDK's generated reference shows, and the check names it when it disagrees", () => {
  const root = repository()
  try {
    mkdirSync(join(root, 'docs/reference'), {recursive: true})
    writeFileSync(join(root, 'docs/reference/ruby-extractor-sdk.md'), '### `VERSION`\n\n```ruby\nVERSION = "0.0.9"\n```\n')
    assert.deepEqual(
      versionProblems(root)
        .filter(problem => problem.file === 'docs/reference/ruby-extractor-sdk.md')
        .map(problem => [problem.line, problem.message]),
      [[4, "The Ruby SDK's reference shows VERSION 0.0.9, not the release version 0.1.0: npm run docs:generate"]],
    )
    assert.ok(setReleaseVersion(root, '0.2.0').includes('docs/reference/ruby-extractor-sdk.md'))
    assert.match(read(root, 'docs/reference/ruby-extractor-sdk.md'), /^VERSION = "0\.2\.0"$/mu)
    assert.deepEqual(
      versionProblems(root).filter(problem => problem.file === 'docs/reference/ruby-extractor-sdk.md'),
      [],
    )
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test("a commit is a release's version commit only when its change is the bump alone", () => {
  const root = repository()
  try {
    writeFileSync(join(root, 'CHANGELOG.md'), '# Changelog\n')
    mkdirSync(join(root, 'changelog.d'))
    writeFileSync(join(root, 'changelog.d/credit.json'), JSON.stringify({team: [], agents: []}))
    writeFileSync(join(root, 'changelog.d/2.md'), '---\nsection: fixes\ncredit: none\n---\n\n- **Fix**.\n')
    gitIn(root, 'init', '--quiet')
    gitIn(root, 'add', '-A')
    gitIn(root, 'commit', '--quiet', '-m', 'cut')
    versionReport(root, {set: '0.2.0', offline: true})
    gitIn(root, 'add', '-A')
    gitIn(root, 'commit', '--quiet', '-m', 'Release 0.2.0')
    assert.equal(notVersionBump(root, 'HEAD^1'), undefined)
    assert.deepEqual(releaseCommitProblems(root, 'HEAD^1', '0.2.0'), [])

    // A dependency that happens to share the release's version looks like the bump line by line; the gate, which
    // bumps the cut again, finds it.
    const sdk = read(root, 'packages/sdk/Cargo.toml').replace('serde = { version = "0.1.0" }', 'serde = { version = "0.2.0" }')
    writeFileSync(join(root, 'packages/sdk/Cargo.toml'), sdk)
    gitIn(root, 'commit', '--quiet', '--amend', '-am', 'Release 0.2.0, and serde')
    assert.equal(notVersionBump(root, 'HEAD^1'), undefined)
    assert.deepEqual(
      releaseCommitProblems(root, 'HEAD^1', '0.2.0').map(problem => problem.file),
      ['packages/sdk/Cargo.toml'],
    )

    // An edit beside the version on a line the bump sets, or to any other file, is more than the bump.
    gitIn(root, 'reset', '--quiet', '--hard', 'HEAD^1')
    versionReport(root, {set: '0.2.0', offline: true})
    const core = read(root, 'packages/js/sdk/package.json').replace('"version": "0.2.0"', '"version": "0.2.0", "private": true')
    writeFileSync(join(root, 'packages/js/sdk/package.json'), core)
    gitIn(root, 'add', '-A')
    gitIn(root, 'commit', '--quiet', '-m', 'Release 0.2.0, and private')
    assert.match(notVersionBump(root, 'HEAD^1') ?? '', /packages\/js\/sdk\/package\.json changes a line beyond its version/u)
    gitIn(root, 'reset', '--quiet', '--hard', 'HEAD^1')
    versionReport(root, {set: '0.2.0', offline: true})
    writeFileSync(join(root, 'packages/py/notes.txt'), 'new\n')
    gitIn(root, 'add', '-A')
    gitIn(root, 'commit', '--quiet', '-m', 'Release 0.2.0, and a file')
    assert.match(notVersionBump(root, 'HEAD^1') ?? '', /packages\/py\/notes\.txt \(A\) isn't a file the bump edits/u)

    // Deleting changelog.d/'s other files isn't folding, and a merge isn't a version commit.
    gitIn(root, 'reset', '--quiet', '--hard', 'HEAD^1')
    versionReport(root, {set: '0.2.0', offline: true})
    rmSync(join(root, 'changelog.d/credit.json'))
    gitIn(root, 'add', '-A')
    gitIn(root, 'commit', '--quiet', '-m', 'Release 0.2.0, without credit')
    assert.match(notVersionBump(root, 'HEAD^1') ?? '', /changelog\.d\/credit\.json \(D\) isn't a fragment the bump folds/u)
    assert.deepEqual(
      releaseCommitProblems(root, 'HEAD^1', '0.2.0').map(problem => problem.file),
      ['changelog.d/credit.json'],
    )
    gitIn(root, 'reset', '--quiet', '--hard', 'HEAD^1')
    const cut = gitIn(root, 'rev-parse', 'HEAD')
    gitIn(root, 'switch', '--quiet', '--create', 'side')
    versionReport(root, {set: '0.2.0', offline: true})
    gitIn(root, 'add', '-A')
    gitIn(root, 'commit', '--quiet', '-m', 'Release 0.2.0 on a side branch')
    gitIn(root, 'switch', '--quiet', '--detach', cut)
    gitIn(root, 'merge', '--quiet', '--no-ff', '--no-edit', 'side')
    assert.match(notVersionBump(root, 'HEAD^1') ?? '', /a merge/u)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})
