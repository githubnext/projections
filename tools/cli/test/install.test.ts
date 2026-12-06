import assert from 'node:assert/strict'
import test from 'node:test'
import {selectParts} from '../src/commands/install.ts'
import {UsageError} from '../src/commands/work/change-set.ts'
import {
  devVersion,
  findEditor,
  formerPackage,
  nextVersion,
  pointAtTarball,
  tarballSpec,
  vsceTarget,
  withoutNpmConfig,
} from '../src/lib/install.ts'

// The next release is the default one unless a test names another, whatever the environment says.
delete process.env.PROJECTIONS_NEXT_VERSION

test('devVersion: the next release, the commit, and a timestamp only for uncommitted changes', () => {
  const now = new Date('2026-11-10T21:07:44.288Z')
  assert.equal(devVersion('0.3.3', '57230f1', false, now), '0.3.4-dev.57230f1')
  assert.equal(devVersion('0.4.0', 'a1b2c3d', true, now), '0.4.1-dev.a1b2c3d.dirty.20261110210744')
  // A prerelease leads to its own release.
  assert.equal(devVersion('0.4.0-rc.1+build', 'a1b2c3d', false, now), '0.4.0-dev.a1b2c3d')
  // An all-digit hash would be a numeric identifier with a leading zero, which semver rejects.
  assert.equal(devVersion('0.0.0', '0123456', false, now), '0.0.1-dev.g0123456')
})

test('nextVersion: the next patch, unless PROJECTIONS_NEXT_VERSION names the release', () => {
  assert.equal(nextVersion('0.3.3'), '0.3.4')
  assert.equal(nextVersion('0.3.3', '0.4.0'), '0.4.0')
  assert.equal(nextVersion('0.3.3+build'), '0.3.4')
  assert.throws(() => nextVersion('0.3.3', '0.4'), /MAJOR\.MINOR\.PATCH/u)
  assert.throws(() => nextVersion('0.3.3', '0.4.0-rc.1'), /MAJOR\.MINOR\.PATCH/u)
  assert.throws(() => nextVersion('0.3.3', '0.04.0'), /MAJOR\.MINOR\.PATCH/u)
})

test("vsceTarget: Node's names to vsce's, and none for unsupported platforms", () => {
  assert.equal(vsceTarget('darwin', 'arm64'), 'darwin-arm64')
  assert.equal(vsceTarget('linux', 'arm'), 'linux-armhf')
  assert.equal(vsceTarget('win32', 'x64'), 'win32-x64')
  assert.equal(vsceTarget('freebsd', 'x64'), undefined)
})

test(
  'tarballSpec: relative when the project and checkout share a directory, absolute otherwise',
  {skip: process.platform === 'win32' && 'The cases are POSIX paths'},
  () => {
    assert.equal(tarballSpec('/work/site/renderer', '/work/projections/dist/dogfood/p.tgz'), 'file:../../projections/dist/dogfood/p.tgz')
    assert.equal(tarballSpec('/tmp/scratch/renderer', '/work/projections/dist/dogfood/p.tgz'), 'file:/work/projections/dist/dogfood/p.tgz')
  },
)

test('pointAtTarball: sets the dependency where it is, and removes only a conflicting override', () => {
  const spec = 'file:../p.tgz'
  const scaffolded = {
    dependencies: {'@githubnext/projections-sdk': '^0.0.0', react: '^19.1.0'},
    overrides: {'@githubnext/projections-sdk': 'file:/old/p.tgz'},
  }
  const {manifest, changes} = pointAtTarball(scaffolded, spec)
  assert.deepEqual(manifest, {dependencies: {'@githubnext/projections-sdk': spec, react: '^19.1.0'}})
  assert.equal(changes.length, 2)
  assert.equal(scaffolded.dependencies['@githubnext/projections-sdk'], '^0.0.0', 'the input is not modified')

  const kept = pointAtTarball(
    {devDependencies: {'@githubnext/projections-sdk': '1.0.0'}, overrides: {'@githubnext/projections-sdk': spec, x: '1'}},
    spec,
  )
  assert.deepEqual(kept.manifest, {
    devDependencies: {'@githubnext/projections-sdk': spec},
    overrides: {'@githubnext/projections-sdk': spec, x: '1'},
  })

  assert.deepEqual(pointAtTarball({name: 'empty'}, spec).manifest, {name: 'empty', dependencies: {'@githubnext/projections-sdk': spec}})
  assert.deepEqual(pointAtTarball(manifest, spec).changes, [], 'running it again changes nothing')
  // npm saves file: specifiers relative; the same file is the same dependency.
  const saved = {
    dependencies: {'@githubnext/projections-sdk': 'file:../work/p.tgz'},
    overrides: {'@githubnext/projections-sdk': 'file:../work/p.tgz'},
  }
  assert.deepEqual(pointAtTarball(saved, 'file:/work/p.tgz', '/site').changes, [])
})

test('formerPackage: a project still on the former SDK name gets the rename and the one-line fix', () => {
  const spec = 'file:../../dist/dogfood/githubnext-projections.tgz'
  assert.equal(formerPackage({dependencies: {'@githubnext/projections-sdk': spec}}, 'renderer'), undefined)
  for (const field of ['dependencies', 'devDependencies'] as const) {
    const found = formerPackage({[field]: {'@githubnext/projections': spec}}, 'renderer')
    assert.match(
      found?.message ?? '',
      /renderer[\\/]package\.json depends on @githubnext\/projections, which was renamed @githubnext\/projections-sdk/u,
    )
    assert.ok(found?.hint.includes(`npm pkg delete "${field}.@githubnext/projections" --prefix renderer,`), found?.hint)
    assert.match(found?.hint ?? '', /replace @githubnext\/projections\/ with @githubnext\/projections-sdk\/ in the renderer's imports/u)
  }
  // Every entry goes, an override's too, and a path with a space is quoted.
  const scaffolded = formerPackage(
    {dependencies: {'@githubnext/projections': spec}, overrides: {'@githubnext/projections': spec}},
    '/work/my renderer',
    'linux',
  )
  assert.ok(
    scaffolded?.hint.includes(
      `npm pkg delete "dependencies.@githubnext/projections" "overrides.@githubnext/projections" --prefix '/work/my renderer',`,
    ),
    scaffolded?.hint,
  )
  const windows = formerPackage({dependencies: {'@githubnext/projections': spec}}, 'C:\\work\\my renderer', 'win32')
  assert.ok(windows?.hint.includes(`--prefix "C:\\work\\my renderer",`), windows?.hint)
  assert.ok(
    formerPackage({dependencies: {'@githubnext/projections': spec}}, 'C:\\work\\renderer', 'win32')?.hint.includes(
      '--prefix C:\\work\\renderer,',
    ),
  )
  // A backslash in a POSIX path is quoted, not left for the shell to take as an escape.
  const escaped = formerPackage({dependencies: {'@githubnext/projections': spec}}, '/work/my\\renderer', 'linux')
  assert.ok(escaped?.hint.includes(`--prefix '/work/my\\renderer',`), escaped?.hint)
})

test("withoutNpmConfig: the project's npm doesn't inherit this workspace's npm run configuration", () => {
  const environment = withoutNpmConfig({
    PATH: '/bin',
    npm_config_registry: 'https://x/',
    NPM_CONFIG_CACHE: '/c',
    npm_package_name: 'w',
    HOME: '/h',
  })
  assert.deepEqual(environment, {PATH: '/bin', HOME: '/h'})
})

test('findEditor: none installs nowhere; auto prefers code, then code-insiders', () => {
  const only = (name: string) => (path: string) => path.endsWith(`/${name}`) || path.endsWith(`\\${name}.cmd`)
  const original = process.env.PATH
  process.env.PATH = process.platform === 'win32' ? 'C:\\bin' : '/opt/bin'
  try {
    assert.equal(
      findEditor('none', () => true),
      undefined,
    )
    assert.equal(findEditor('auto', () => true)?.name, 'code')
    assert.equal(findEditor('auto', only('code-insiders'))?.name, 'code-insiders')
    assert.equal(findEditor('code', only('code-insiders')), undefined)
  } finally {
    process.env.PATH = original
  }
})

test('selectParts: every part by default, in install order, and unknown parts are usage errors', () => {
  assert.deepEqual(selectParts(undefined), ['cli', 'vscode', 'npm'])
  assert.deepEqual(selectParts(['npm,cli']), ['cli', 'npm'])
  assert.throws(() => selectParts(['vsix']), UsageError)
})
