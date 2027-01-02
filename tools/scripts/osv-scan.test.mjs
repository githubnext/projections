import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {test} from 'node:test'
import {
  changedPackages,
  goPackages,
  lockedPackages,
  nugetPackages,
  pythonLockPackages,
  requirementsPackages,
  scanned,
  vendoredCrate,
} from './osv-lockfiles.mjs'
import {dueAllowances} from './osv-scan.mjs'

const fixtures = new URL('../../packages/extractors/python-dependencies/tests/fixtures/', import.meta.url)
const names = packages => packages.map(({name, version}) => `${name}@${version}`)

test('a NuGet lockfile gives every framework its packages, not its project references', () => {
  const lock = {
    version: 1,
    dependencies: {
      'net8.0': {
        'Newtonsoft.Json': {type: 'Direct', requested: '[13.0.3, )', resolved: '13.0.3'},
        'System.Memory': {type: 'Transitive', resolved: '4.5.5'},
        Shared: {type: 'Project'},
      },
      'netstandard2.0': {'System.Memory': {type: 'Transitive', resolved: '4.5.4'}},
    },
  }
  assert.deepEqual(nugetPackages(lock), [
    {ecosystem: 'NuGet', name: 'Newtonsoft.Json', version: '13.0.3', at: 'net8.0'},
    {ecosystem: 'NuGet', name: 'System.Memory', version: '4.5.5', at: 'net8.0'},
    {ecosystem: 'NuGet', name: 'System.Memory', version: '4.5.4', at: 'netstandard2.0'},
  ])
})

test('a go.mod gives its required modules after its replace directives, without local replacements', () => {
  const mod = [
    'module example.com/shop',
    '',
    'go 1.24.0',
    '',
    'require golang.org/x/net v0.30.0 // indirect',
    'require\tgolang.org/x/text v0.20.0',
    'require  (',
    '\tgithub.com/go-chi/chi/v5 v5.1.0',
    '\texample.com/forked v1.0.0',
    '\texample.com/local v0.0.0',
    '\texample.com/pinned v1.2.0',
    ')',
    'replace example.com/forked => example.com/fork v1.0.1',
    'replace (',
    '\texample.com/local => ../local',
    '\texample.com/pinned v1.1.0 => example.com/other v9.0.0',
    ')',
  ].join('\n')
  assert.deepEqual(names(goPackages(mod)), [
    'golang.org/x/net@v0.30.0',
    'golang.org/x/text@v0.20.0',
    'github.com/go-chi/chi/v5@v5.1.0',
    'example.com/fork@v1.0.1',
    'example.com/pinned@v1.2.0',
  ])
})

test('a requirements file gives its exact pins, hashed or continued, and skips ranges, options and comments', () => {
  const text = [
    '# tools',
    '--index-url https://example.com/simple/',
    'tiktoken==0.14.0',
    'uvicorn[standard] == 0.30.1 ; python_version >= "3.10"',
    'legacy===1.0  # an arbitrary-equality pin',
    'Django==4.2.0 --hash=sha256:aaaa --hash=sha256:bbbb',
    'idna==3.10 \\',
    '    --hash=sha256:cccc \\',
    '    --hash=sha256:dddd',
    '    # via requests',
    'numpy>=1.26,<3',
    'Django>=4.2,<6',
    '-e .',
  ].join('\n')
  assert.deepEqual(names(requirementsPackages(text)), ['tiktoken@0.14.0', 'uvicorn@0.30.1', 'legacy@1.0', 'Django@4.2.0', 'idna@3.10'])
})

test("uv and Poetry lockfiles give PyPI's packages, not workspace members", async () => {
  const uv = pythonLockPackages(await readFile(new URL('uv-workspace/uv.lock', fixtures), 'utf8'))
  assert.ok(names(uv).includes('anyio@4.16.0'))
  assert.ok(
    uv.every(({name}) => !name.startsWith('harbor')),
    'workspace members are editable or virtual sources',
  )
  const poetry = pythonLockPackages(await readFile(new URL('poetry/poetry.lock', fixtures), 'utf8'))
  assert.ok(names(poetry).includes('anyio@4.16.0'))
  const fromPath = '[[package]]\nname = "local"\nversion = "0.1.0"\n\n[package.source]\ntype = "directory"\nurl = "../local"\n'
  assert.deepEqual(pythonLockPackages(fromPath), [])
})

test('the scan reads dependency files outside test data', () => {
  const paths = [
    'packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/packages.lock.json',
    'packages/extractors/sdk-go/go.mod',
    'packages/extractors/sdk-go/go.sum',
    'tools/scripts/tokens/requirements.txt',
    'service/requirements-dev.txt',
    'service/uv.lock',
    'service/poetry.lock',
    'packages/extractors/python-dependencies/tests/fixtures/uv-workspace/uv.lock',
    'packages/extractors/sdk-go/publicapi/testdata/ledger/go.mod',
    'README.md',
  ]
  assert.deepEqual(
    scanned(paths).map(({path}) => path),
    [
      'packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/packages.lock.json',
      'packages/extractors/sdk-go/go.mod',
      'tools/scripts/tokens/requirements.txt',
      'service/requirements-dev.txt',
      'service/uv.lock',
      'service/poetry.lock',
    ],
  )
})

test("a vendored crate is scanned as the crates.io package it was copied from, by its manifest's [package]", () => {
  const manifest = '[package]\nedition = "2024"\nname = "starlark"\nversion = "0.14.3"\n\n[dependencies.serde]\nversion = "1.0"\n'
  assert.deepEqual(vendoredCrate(manifest), [{ecosystem: 'crates.io', name: 'starlark', version: '0.14.3'}])
  assert.deepEqual(vendoredCrate('[dependencies.serde]\nversion = "1.0"\n'), [])
  assert.deepEqual(
    scanned(['packages/vendor/starlark/Cargo.toml', 'packages/cli/Cargo.toml']).map(({path}) => path),
    ['packages/vendor/starlark/Cargo.toml'],
  )
})

test("a pull request's check covers only the dependencies it adds or moves to another version", () => {
  const revision = files => ({paths: Object.keys(files), read: path => files[path]})
  const lock = packages =>
    JSON.stringify({packages: Object.fromEntries(packages.map(([name, version]) => [`node_modules/${name}`, {version}]))})
  const base = revision({
    'package-lock.json': lock([
      ['ws', '8.23.0'],
      ['glob', '14.0.6'],
      ['left-pad', '1.3.0'],
    ]),
    'service/requirements.txt': 'django==5.2.1\nrequests==2.32.3\n',
  })
  const head = revision({
    'package-lock.json': lock([
      ['ws', '8.23.1'],
      ['glob', '14.0.6'],
      ['minimatch', '11.0.22'],
    ]),
    'service/requirements.txt': 'django==5.2.1\nrequests==2.32.4\n',
  })
  // glob and django, which the change leaves alone, aren't checked, so an advisory in them can't fail it.
  assert.deepEqual(names(changedPackages(lockedPackages(base.paths, base.read), lockedPackages(head.paths, head.read))), [
    'ws@8.23.1',
    'minimatch@11.0.22',
    'requests@2.32.4',
  ])
  // A revision without a root lockfile has no npm or crates.io packages, rather than failing.
  assert.deepEqual(
    names(lockedPackages(['service/requirements.txt'], path => (path === 'service/requirements.txt' ? 'django==5.2.1\n' : undefined))),
    ['django@5.2.1'],
  )
})

test('a check compares each lockfile with itself, and names as their ecosystem does', () => {
  const nuget = packages =>
    JSON.stringify({dependencies: {'net8.0': Object.fromEntries(packages.map(([name, resolved]) => [name, {type: 'Direct', resolved}]))}})
  const base = {
    'a/packages.lock.json': nuget([['Newtonsoft.Json', '13.0.1']]),
    'b/packages.lock.json': nuget([['Newtonsoft.Json', '13.0.3']]),
    'service/requirements.txt': 'Django==5.2.1\nzope.interface==7.2\n',
  }
  const head = {
    'a/packages.lock.json': nuget([['newtonsoft.json', '13.0.1']]),
    'b/packages.lock.json': nuget([['Newtonsoft.Json', '13.0.1']]),
    'service/requirements.txt': 'django==5.2.1\nzope_interface==7.2\n',
  }
  const locked = files => lockedPackages(Object.keys(files), path => files[path])
  // b moves down to a version a already locked, which is still a move; the renamed spellings aren't.
  assert.deepEqual(names(changedPackages(locked(base), locked(head))), ['Newtonsoft.Json@13.0.1'])
  // Swapping two pins' environment markers moves Python 3.12 back to 2.32.3.
  const markers = (older, newer) => ({
    'requirements.txt': `requests==2.32.3; python_version ${older}\nrequests==2.32.4; python_version ${newer}\n`,
  })
  assert.deepEqual(names(changedPackages(locked(markers('< "3.12"', '>= "3.12"')), locked(markers('>= "3.12"', '< "3.12"')))), [
    'requests@2.32.3',
    'requests@2.32.4',
  ])
  // A marker's quotes and spacing aren't a change.
  assert.deepEqual(names(changedPackages(locked(markers('< "3.12"', '>= "3.12"')), locked(markers("<'3.12'", ">=  '3.12'")))), [])
  // Nor in a uv.lock, where swapping two versions' resolution markers moves each environment.
  const uv = (older, newer) => ({
    'uv.lock': ['2.32.3', '2.32.4']
      .map(
        (version, index) =>
          `[[package]]\nname = "requests"\nversion = "${version}"\nsource = { registry = "https://pypi.org/simple" }\nresolution-markers = [\n    "python_full_version ${[older, newer][index]}",\n]\n`,
      )
      .join('\n'),
  })
  assert.deepEqual(names(changedPackages(locked(uv("< '3.12'", ">= '3.12'")), locked(uv(">= '3.12'", "< '3.12'")))), [
    'requests@2.32.3',
    'requests@2.32.4',
  ])
  // Within one file too: net9.0 moves to the version net8.0 already locks, and a's ws to the version hoisted for the root.
  const frameworks = net9 =>
    JSON.stringify({dependencies: {'net8.0': {X: {type: 'Direct', resolved: '1.0.0'}}, 'net9.0': {X: {type: 'Direct', resolved: net9}}}})
  const npm = packages =>
    JSON.stringify({
      packages: {'': {dependencies: {a: '^1.0.0', ws: '*'}}, 'node_modules/a': {version: '1.0.0', dependencies: {ws: '*'}}, ...packages},
    })
  const before = {
    'package-lock.json': npm({'node_modules/ws': {version: '8.0.0'}, 'node_modules/a/node_modules/ws': {version: '7.0.0'}}),
    'packages.lock.json': frameworks('2.0.0'),
  }
  const after = {'package-lock.json': npm({'node_modules/ws': {version: '8.0.0'}}), 'packages.lock.json': frameworks('1.0.0')}
  assert.deepEqual(names(changedPackages(locked(before), locked(after))), ['ws@8.0.0', 'X@1.0.0'])
  // npm hoisting a's unchanged ws once the root drops its own isn't a change.
  const hoisted = {
    'package-lock.json': JSON.stringify({
      packages: {
        '': {dependencies: {a: '^1.0.0'}},
        'node_modules/a': {version: '1.0.0', dependencies: {ws: '*'}},
        'node_modules/ws': {version: '7.0.0'},
      },
    }),
  }
  assert.deepEqual(names(changedPackages(locked(before), locked(hoisted))), [])
})

test('a dependant that moves to a version locked elsewhere is a change, and one upgraded with the versions it keeps is not', () => {
  const locked = files => lockedPackages(Object.keys(files), path => files[path])
  const changed = (before, after) => names(changedPackages(locked(before), locked(after)))
  const npm = packages => ({'package-lock.json': JSON.stringify({packages: {'': {dependencies: {a: '*', b: '*'}}, ...packages}})})
  const b = {
    'node_modules/b': {version: '1.0.0', dependencies: {a: '2'}},
    'node_modules/b/node_modules/a': {version: '2.0.0', dependencies: {ws: '8'}},
  }
  // Two installed copies of a: a@1 moves from its own ws@7 to the ws@8 a@2 already uses.
  assert.deepEqual(
    changed(
      npm({
        ...b,
        'node_modules/a': {version: '1.0.0', dependencies: {ws: '*'}},
        'node_modules/a/node_modules/ws': {version: '7.0.0'},
        'node_modules/ws': {version: '8.0.0'},
      }),
      npm({...b, 'node_modules/a': {version: '1.0.0', dependencies: {ws: '*'}}, 'node_modules/ws': {version: '8.0.0'}}),
    ),
    ['ws@8.0.0'],
  )
  // Two copies of a@1.0.0, one moving to the ws the other already uses: a@1.0.0 already used it, so it isn't new.
  const twins = first => ({
    'node_modules/a': {version: '1.0.0', dependencies: {ws: '*'}},
    ...(first ? {'node_modules/a/node_modules/ws': {version: first}} : {}),
    'node_modules/b': {version: '1.0.0', dependencies: {a: '*'}},
    'node_modules/b/node_modules/a': {version: '1.0.0', dependencies: {ws: '*'}},
    'node_modules/ws': {version: '8.0.0'},
  })
  assert.deepEqual(changed(npm(twins('7.0.0')), npm(twins(undefined))), [])
  // An alias moving to another alias's ws; the root moving to a's.
  const aliases = first => ({
    'package-lock.json': JSON.stringify({
      packages: {
        '': {dependencies: {first: `npm:ws@${first}`, second: 'npm:ws@8.0.0'}},
        'node_modules/first': {name: 'ws', version: first},
        'node_modules/second': {name: 'ws', version: '8.0.0'},
      },
    }),
  })
  assert.deepEqual(changed(aliases('7.0.0'), aliases('8.0.0')), ['ws@8.0.0'])
  const root = (rootWs, nested) => ({
    'package-lock.json': JSON.stringify({
      packages: {
        '': {dependencies: {a: '*', ws: '*'}},
        'node_modules/a': {version: '1.0.0', dependencies: {ws: '*'}},
        'node_modules/ws': {version: rootWs},
        ...nested,
      },
    }),
  })
  assert.deepEqual(changed(root('7.0.0', {'node_modules/a/node_modules/ws': {version: '8.0.0'}}), root('8.0.0', {})), ['ws@8.0.0'])
  // a's upgrade is the change, not the ws it keeps.
  const upgrade = version => npm({'node_modules/a': {version, dependencies: {ws: '*'}}, 'node_modules/ws': {version: '8.0.0'}})
  assert.deepEqual(changed(upgrade('1.0.0'), upgrade('1.1.0')), ['a@1.1.0'])
  // The root's a moves to the a@2 nested under b, which keeps its ws: a moved, and nothing gets another ws.
  const kept = version =>
    npm({
      'node_modules/a': {version, dependencies: {ws: '*'}},
      'node_modules/b': {version: '1.0.0', dependencies: {a: '2'}},
      'node_modules/b/node_modules/a': {version: '2.0.0', dependencies: {ws: '*'}},
      'node_modules/ws': {version: '8.0.0'},
    })
  assert.deepEqual(changed(kept('1.0.0'), kept('2.0.0')), ['a@2.0.0'])
  // a@1 shared by the root, b and c becomes a@2 for the root and nested copies of a@1 for b and c: nothing moved.
  const shared = (rootA, nested) =>
    npm({
      'node_modules/a': {version: rootA, dependencies: {ws: '*'}},
      'node_modules/b': {version: '1.0.0', dependencies: {a: '1'}},
      'node_modules/c': {version: '1.0.0', dependencies: {a: '1'}},
      ...nested,
      'node_modules/ws': {version: '8.0.0'},
    })
  const copy = {version: '1.0.0', dependencies: {ws: '*'}}
  assert.deepEqual(
    changed(shared('1.0.0', {}), shared('2.0.0', {'node_modules/b/node_modules/a': copy, 'node_modules/c/node_modules/a': copy})),
    ['a@2.0.0'],
  )
  // a@2 goes, and the a@1 that stays moves to the ws a@2 had.
  const leaving = packages =>
    npm({'node_modules/a': {version: '1.0.0', dependencies: {ws: '*'}}, 'node_modules/ws': {version: '8.0.0'}, ...packages})
  const both = {
    'node_modules/a/node_modules/ws': {version: '7.0.0'},
    'node_modules/b': {version: '1.0.0', dependencies: {a: '2'}},
    'node_modules/b/node_modules/a': {version: '2.0.0', dependencies: {ws: '*'}},
  }
  assert.deepEqual(changed(leaving(both), leaving({'node_modules/b': {version: '1.0.0'}})), ['ws@8.0.0'])
  // A workspace crate moves from foo 2 to the foo 1 bar already locks.
  const registry = 'source = "registry+https://github.com/rust-lang/crates.io-index"'
  const cargo = (app, foos) => ({
    'Cargo.lock': [
      `[[package]]\nname = "app"\nversion = "0.1.0"\ndependencies = [\n "bar",\n "${app}",\n]\n`,
      `[[package]]\nname = "bar"\nversion = "1.0.0"\n${registry}\ndependencies = [\n "foo 1.0.0",\n]\n`,
      ...foos.map(version => `[[package]]\nname = "foo"\nversion = "${version}"\n${registry}\n`),
    ].join('\n'),
  })
  assert.deepEqual(changed(cargo('foo 2.0.0', ['1.0.0', '2.0.0']), cargo('foo', ['1.0.0'])), ['foo@1.0.0'])
  // A path crate and a crates.io crate of one name and version: the source says which app depends on.
  const sources = source => ({
    'Cargo.lock': [
      `[[package]]\nname = "app"\nversion = "0.1.0"\ndependencies = [\n "foo 1.0.0 (${source})",\n]\n`,
      '[[package]]\nname = "foo"\nversion = "1.0.0"\n',
      `[[package]]\nname = "foo"\nversion = "1.0.0"\n${registry}\n`,
    ].join('\n'),
  })
  assert.deepEqual(changed(sources('path+file:///foo'), sources('registry+https://github.com/rust-lang/crates.io-index')), ['foo@1.0.0'])
})

test('an allowance is due at the release it names and every later one, a prerelease of it included', () => {
  const text = JSON.stringify({
    allowances: [
      {ids: ['RUSTSEC-2020-0163'], revisit: '0.16.0'},
      {ids: ['GHSA-p9q2-3w37-w9wr'], revisit: '0.15.2'},
      {ids: ['RUSTSEC-2024-0436'], revisit: '1.0.0'},
    ],
  })
  const due = version => dueAllowances(text, version).flatMap(({ids}) => ids)
  assert.deepEqual(due('0.15.0'), [])
  assert.deepEqual(due('0.15.10'), ['GHSA-p9q2-3w37-w9wr'])
  assert.deepEqual(due('0.16.0-beta.1'), ['RUSTSEC-2020-0163', 'GHSA-p9q2-3w37-w9wr'])
  assert.deepEqual(due('1.2.0'), ['RUSTSEC-2020-0163', 'GHSA-p9q2-3w37-w9wr', 'RUSTSEC-2024-0436'])
})
