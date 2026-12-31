import assert from 'node:assert/strict'
import test from 'node:test'
import {
  baseRevision,
  check,
  codeLines,
  entryLineCeiling,
  extractorBuiltIns,
  goDeclarations,
  goImports,
  goRefers,
  rendererBuiltIns,
  registryFromFiles,
  registryPaths,
  rustModules,
  rustCode,
  rustPathDependencies,
  scriptImports,
  sdkSpecifiers,
} from './check-built-ins.mjs'

/** An in-memory repository of `files` (path to text). */
function repository(files) {
  return {
    read: path => files[path],
    list: directory => {
      const names = Object.keys(files)
        .filter(path => path.startsWith(`${directory}/`) && !path.slice(directory.length + 1).includes('/'))
        .map(path => path.slice(directory.length + 1))
      return names.length ? names : undefined
    },
  }
}

const context = {sdkExports: {'./kit': {}, './extractor': {}}, sdkBundled: new Set(['@githubnext/projections-renderer-kit'])}

/** A Go built-in with public parts: a Rust runner, a library package in the Go SDK, a one-line program and an extension test. */
const goFiles = {
  'packages/extractors/sdk-go/go.mod': 'module github.com/githubnext/projections/packages/extractors/sdk-go\n\ngo 1.24.0\n',
  'packages/extractors/sdk-go/flows/flows.go':
    'package flows\n\n// Default is the composition.\nfunc Default() []Pass { return nil }\n\ntype (\n\tPass func() error\n\tother int\n)\n',
  'packages/extractors/sdk-go/flows/extend_test.go':
    'package flows_test\n\nimport (\n\t"testing"\n\n\t"github.com/githubnext/projections/packages/extractors/sdk-go/flows"\n)\n\nfunc TestExtend(t *testing.T) { _ = append(flows.Default(), nil) }\n',
  'packages/extractors/sdk-go/cmd/flows/main.go':
    'package main\n\nimport (\n\t"os"\n\n\t"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"\n\t"github.com/githubnext/projections/packages/extractors/sdk-go/flows"\n)\n\nfunc main() { extractor.Run(os.Stdin, flows.Default()) }\n',
  'packages/extractors/flows/Cargo.toml':
    '[package]\nname = "projections-extractor-flows"\n\n[dependencies]\nanyhow = "1"\nprojections-extractor-go-support = { path = "../go-support" }\nprojections-extractor-sdk = { path = "../sdk" }\n\n[dev-dependencies]\nprojections-extractor-testing = { path = "../testing" }\n',
  'packages/extractors/flows/src/lib.rs': '//! Flows.\npub fn collect() {}\n\n#[cfg(test)]\nmod tests;\n',
  'packages/extractors/flows/README.md': '# Flows\n\n## Extending\n\nCompose flows.Default.\n',
}
const goDeclaration = {
  library: 'packages/extractors/sdk-go/flows',
  entry: ['packages/extractors/flows/src/lib.rs', 'packages/extractors/sdk-go/cmd/flows/main.go'],
  runtime: 'packages/extractors/go-support',
  composition: 'flows.Default',
  conformance: 'packages/extractors/sdk-go/flows/extend_test.go',
}

const run = (files, registry, options = {}) =>
  check({builtIns: ['extractors/flows', 'renderers/graph'], registry, repo: repository(files), context, ...options})

test('the built-ins are the catalog’s extractors and the renderers the Inspector bundles', () => {
  const catalog =
    'register! {\n    projections_extractor_go_request_flows => GO_TIMEOUT,\n    projections_extractor_rails_routes => 1,\n}\n'
  assert.deepEqual(extractorBuiltIns(catalog), ['extractors/go-request-flows', 'extractors/rails-routes'])
  const inspector = {
    dependencies: {
      '@githubnext/projections-renderer-sdk': '0',
      '@githubnext/projections-renderer-testing': '0',
      '@githubnext/projections-renderer-graph': '0',
      '@githubnext/projections-engine': '0',
    },
  }
  assert.deepEqual(rendererBuiltIns(inspector), ['renderers/graph'])
})

test('a Go built-in with public parts passes every check', () => {
  assert.deepEqual(run(goFiles, {parts: {'extractors/flows': goDeclaration}, pending: ['renderers/graph']}), [])
})

test('every built-in declares its parts or is pending, never both, and pending names only built-ins', () => {
  assert.deepEqual(run(goFiles, {parts: {}, pending: ['renderers/graph', 'renderers/gone']}), [
    '.built-ins: extractors/flows is a built-in without declared parts; declare its library, entry, composition and conformance test under parts (docs/design/built-ins-from-public-parts.md)',
    '.built-ins: renderers/gone is not a built-in; remove it from pending',
  ])
  assert.deepEqual(run(goFiles, {parts: {'extractors/flows': goDeclaration}, pending: ['extractors/flows', 'renderers/graph']}), [
    '.built-ins: extractors/flows declares its parts: remove it from pending',
  ])
})

test('split registry files own exactly one matching identity', () => {
  const files = [
    ['.built-ins/extractors/flows.yaml', 'parts: {}\npending: [extractors/flows]\n'],
    ['.built-ins/renderers/graph.yaml', 'parts:\n  renderers/graph:\n    library: x\npending: []\n'],
  ]
  const loaded = registryFromFiles(files)
  assert.deepEqual(loaded.problems, [])
  assert.deepEqual(loaded.registry.pending, ['extractors/flows'])
  assert.deepEqual(Object.keys(loaded.registry.parts), ['renderers/graph'])
  assert.match(
    registryFromFiles([['.built-ins/extractors/flows.yaml', 'parts: {}\npending: [renderers/graph]']]).problems[0],
    /exactly extractors\/flows/u,
  )
  assert.match(
    registryFromFiles([['.built-ins/extractors/flows.yaml', 'parts: {}\npending: [extractors/flows, renderers/graph]']]).problems[0],
    /exactly extractors\/flows/u,
  )
  assert.match(registryFromFiles([['.built-ins/extractors/flows.yaml', 'pending: [']]).problems[0], /invalid YAML/u)
  // A base revision's files may name the parts key differently; the working tree's may not.
  const renamed = [['.built-ins/renderers/graph.yaml', 'earlier:\n  renderers/graph:\n    library: x\npending: []\n']]
  assert.deepEqual(registryFromFiles(renamed, {base: true}), {
    registry: {parts: {'renderers/graph': {library: 'x'}}, pending: []},
    problems: [],
  })
  assert.deepEqual(registryFromFiles(renamed).problems, ['.built-ins/renderers/graph.yaml: expected parts and pending'])
  assert.match(registryFromFiles([['.built-ins/extractors/flows.txt', '']]).problems[0], /expected .built-ins/u)
})

test('registry discovery treats working and base trees alike', () => {
  assert.deepEqual(
    registryPaths([
      '.built-ins/README.md',
      '.built-ins/extractors/flows.yaml',
      '.built-ins/extractors/nested/other.yaml',
      '.built-ins/renderers/invalid.txt',
      '.built-ins/other/entry.yaml',
    ]),
    ['.built-ins/extractors/flows.yaml', '.built-ins/renderers/invalid.txt'],
  )
})

test('pending only shrinks: an entry missing from the base list, or a built-in new since the base, is an addition', () => {
  const registry = {parts: {}, pending: ['extractors/flows', 'renderers/graph']}
  assert.deepEqual(run(goFiles, registry, {basePending: ['extractors/flows', 'renderers/graph', 'renderers/old']}), [])
  assert.match(
    run(goFiles, registry, {basePending: ['renderers/graph']})[0],
    /extractors\/flows was added to pending; the list only shrinks/u,
  )
  // Before the list existed, only built-ins already in the base revision may be pending.
  const existed = name => name === 'renderers/graph'
  assert.match(run(goFiles, registry, {existedInBase: existed})[0], /extractors\/flows was added to pending/u)
  assert.deepEqual(run(goFiles, registry, {existedInBase: () => true}), [])
})

test('a Go library is a public, importable package with exported names', () => {
  const declared = library => ({parts: {'extractors/flows': {...goDeclaration, library}}, pending: ['renderers/graph']})
  const files = {
    ...goFiles,
    'packages/extractors/sdk-go/internal/core/core.go': 'package core\n\nfunc Core() {}\n',
    'packages/extractors/go-support/helper/go.mod': 'module github.com/githubnext/projections/collectors/go\n',
    'packages/extractors/go-support/helper/flows/flows.go': 'package flows\n\nfunc private() {}\n',
  }
  const problems = run(files, declared(['packages/extractors/sdk-go/internal/core', 'packages/extractors/go-support/helper/flows']))
  assert.ok(problems.some(problem => problem.includes('internal/core is an internal package')))
  assert.ok(
    problems.some(problem => problem.includes("module github.com/githubnext/projections/collectors/go, which go get can't resolve")),
  )
  assert.ok(problems.some(problem => problem.includes('helper/flows exports nothing')))
  assert.ok(run(files, declared('packages/extractors/sdk-go/cmd/flows')).some(problem => problem.includes('is a main package, a program')))
})

test('a Go entry imports only public API and uses nothing declared beside it', () => {
  const files = {
    ...goFiles,
    'packages/extractors/sdk-go/cmd/flows/main.go':
      'package main\n\nimport "github.com/githubnext/projections/packages/extractors/sdk-go/internal/core"\n\n// convention uses the private helper.\nfunc main() { core.Run(convention(), "convention") }\n',
    'packages/extractors/sdk-go/cmd/flows/convention.go': 'package main\n\nfunc convention() int { return 0 }\n',
  }
  const problems = run(files, {parts: {'extractors/flows': goDeclaration}, pending: ['renderers/graph']})
  assert.ok(
    problems.some(problem => problem.includes('imports github.com/githubnext/projections/packages/extractors/sdk-go/internal/core')),
  )
  assert.ok(
    problems.some(problem => problem.includes('uses convention, declared beside it in packages/extractors/sdk-go/cmd/flows/convention.go')),
  )
})

test('a Rust entry declares no private modules and depends only on its library, runtime and the SDK', () => {
  const files = {
    ...goFiles,
    'packages/extractors/flows/src/lib.rs': '//! Flows.\nmod detail;\npub fn collect() {}\n\n#[cfg(test)]\nmod tests;\n',
    'packages/extractors/flows/Cargo.toml':
      '[package]\nname = "projections-extractor-flows"\n\n[dependencies]\nprojections-extractor-sdk = { path = "../sdk" }\nprojections-extractor-ruby-support = { path = "../ruby-support" }\n',
  }
  const problems = run(files, {parts: {'extractors/flows': goDeclaration}, pending: ['renderers/graph']})
  assert.ok(problems.some(problem => problem.includes('declares module detail')))
  assert.ok(problems.some(problem => problem.includes('depends on packages/extractors/ruby-support')))
})

test('a renderer entry imports its library and the published SDK, nothing private', () => {
  const files = {
    'packages/renderers/graph/src/main.tsx':
      "import {mount} from '@githubnext/projections-renderer-kit'\nimport {layout} from '../../graph-core/src/layout'\nimport {view} from './view'\nimport {engine} from '@githubnext/projections-engine'\nmount(view(layout(engine)))\n",
    'packages/renderers/graph/src/view.tsx': 'export const view = () => null\n',
    'packages/renderers/graph/test/extend.test.mjs':
      "import test from 'node:test'\nimport {architecture} from '@githubnext/projections-sdk/graph'\ntest('extends', () => architecture.with([]))\n",
    'packages/renderers/graph/README.md': '# Graph\n',
  }
  const declaration = {
    library: '@githubnext/projections-sdk/graph',
    entry: ['packages/renderers/graph/src/main.tsx', 'packages/renderers/graph/src/view.tsx'],
    composition: 'architecture.with',
    conformance: 'packages/renderers/graph/test/extend.test.mjs',
  }
  const problems = check({
    builtIns: ['renderers/graph'],
    registry: {parts: {'renderers/graph': declaration}},
    repo: repository(files),
    context,
  })
  assert.deepEqual(problems, [
    'renderers/graph: @githubnext/projections-sdk/graph is not an export of @githubnext/projections-sdk (packages/sdk/package.json), the published TypeScript SDK, or of a first-party extractor package',
    'renderers/graph: packages/renderers/graph/src/main.tsx imports ../../graph-core/src/layout, private code beside the entry rather than its library',
    "renderers/graph: packages/renderers/graph/src/main.tsx imports @githubnext/projections-engine, which @githubnext/projections-sdk doesn't publish",
    'renderers/graph: packages/renderers/graph/README.md has no "## Extending" section: say how to compose a convention on top',
  ])
})

test('a library may be an export of a first-party extractor package, which its entry imports', () => {
  const files = {
    'packages/extractors/drizzle-schema/Cargo.toml':
      '[package]\nname = "projections-extractor-drizzle-schema"\n\n[dependencies]\nprojections-extractor-sdk = { path = "../sdk" }\n',
    'packages/extractors/drizzle-schema/src/lib.rs': '//! Drizzle.\npub fn collect() {}\n',
    'packages/extractors/drizzle-schema/src/run.ts': "import {run} from '@githubnext/projections-drizzle'\nawait run()\n",
    'packages/extractors/drizzle-typescript/test/extend.test.ts':
      "import test from 'node:test'\nimport {defaults} from '@githubnext/projections-drizzle'\ntest('extends', () => defaults().before('x', {}))\n",
    'packages/extractors/drizzle-schema/README.md': '# Drizzle\n\n## Extending\n\nCompose defaults.\n',
  }
  const declaration = {
    library: '@githubnext/projections-drizzle',
    entry: ['packages/extractors/drizzle-schema/src/lib.rs', 'packages/extractors/drizzle-schema/src/run.ts'],
    composition: 'defaults',
    conformance: 'packages/extractors/drizzle-typescript/test/extend.test.ts',
  }
  const packages = {'@githubnext/projections-drizzle': {'.': {}, './schema': {}, './blocked': null}}
  const problems = library =>
    check({
      builtIns: ['extractors/drizzle-schema'],
      registry: {parts: {'extractors/drizzle-schema': {...declaration, library}}},
      repo: repository(files),
      context: {...context, packageExports: packages},
    })
  assert.deepEqual(problems('@githubnext/projections-drizzle'), [])
  // A `null` target blocks the subpath, as Node reads it.
  assert.ok(problems('@githubnext/projections-drizzle/blocked').some(problem => problem.includes('blocked is not an export')))
  const private_ = problems('@githubnext/projections-drizzle/private')
  for (const problem of [
    'extractors/drizzle-schema: @githubnext/projections-drizzle/private is not an export of @githubnext/projections-sdk (packages/sdk/package.json), the published TypeScript SDK, or of a first-party extractor package',
    "extractors/drizzle-schema: packages/extractors/drizzle-schema/src/run.ts imports @githubnext/projections-drizzle, which @githubnext/projections-sdk doesn't publish",
  ]) {
    assert.ok(private_.includes(problem), problem)
  }
})

test('the conformance test composes the default composition through the library, and the README says how', () => {
  const files = {
    ...goFiles,
    'packages/extractors/sdk-go/flows/extend_test.go': 'package flows\n\nfunc helper() {}\n',
    'packages/extractors/flows/README.md': '# Flows\n\n## Extended reading\n',
  }
  const problems = run(files, {parts: {'extractors/flows': goDeclaration}, pending: ['renderers/graph']})
  assert.ok(problems.some(problem => problem.includes('is not a test')))
  assert.ok(problems.some(problem => problem.includes('has no "## Extending" section')))
  assert.match(
    run(goFiles, {parts: {'extractors/flows': {library: 'x'}}, pending: ['renderers/graph']})[0],
    /declares no entry, composition, conformance/u,
  )
})

test('an entry stays a composition: its code lines, tests aside, stay under the ceiling', () => {
  const body = Array.from({length: entryLineCeiling + 1}, (_, index) => `    let _v${index} = ${index};`).join('\n')
  assert.equal(
    codeLines('lib.rs', `//! Docs.\n// A comment.\nfn f() {\n${body}\n}\n#[cfg(test)]\nmod tests {\n${body}\n}\n`),
    entryLineCeiling + 3,
  )
  const files = {...goFiles, 'packages/extractors/flows/src/lib.rs': `//! Flows.\npub fn collect() {\n${body}\n}\n`}
  assert.ok(
    run(files, {parts: {'extractors/flows': goDeclaration}, pending: ['renderers/graph']}).some(problem =>
      problem.includes(`more than the ${entryLineCeiling} a composition needs`),
    ),
  )
})

test('source readers find code, not comments or strings', () => {
  const go =
    'package main\n\nimport (\n\t"fmt"\n\tx "example.com/x"\n)\n\nimport "os"\n\nconst (\n\tA = 1\n\t_ = 2\n)\n\nvar b, c = 1, 2\n\nfunc (r T) Method() {}\nfunc helper() { fmt.Println("helper in a string") }\n'
  assert.deepEqual(goImports(go), ['fmt', 'example.com/x', 'os'])
  assert.deepEqual(goDeclarations(go), ['A', 'b', 'c', 'helper'])
  assert.equal(goRefers('func f() { x.helper(); s := "helper" } // helper', 'helper'), false)
  assert.equal(goRefers('func f() { helper() }', 'helper'), true)
  assert.deepEqual(rustModules('mod a;\npub mod b;\npub(crate) mod c;\n// mod d;\nmod e {\n}\n#[cfg(test)]\nmod tests;\n'), [
    'a',
    'b',
    'c',
    'e',
  ])
  assert.deepEqual(
    rustPathDependencies(
      'packages/extractors/x',
      '[dependencies]\na = { path = "../a" }\nb = "1"\n\n[dev-dependencies]\nc = { path = "../c" }\n',
    ),
    ['packages/extractors/a'],
  )
  assert.deepEqual(scriptImports("import a from './a'\nexport {b} from \"b\"\nconst c = await import('c')\n// import d from 'd'\n"), [
    './a',
    'b',
    'c',
  ])
})

test('review regressions: whole declarations, field keys, Cargo tables, test-only items and SDK entries', () => {
  // Every name of a declaration, single or grouped.
  assert.deepEqual(goDeclarations('package x\n\nvar unused, convention = 1, 2\nconst (\n\ta, B = 1, 2\n\tc int = 3\n)\n'), [
    'unused',
    'convention',
    'a',
    'B',
    'c',
  ])
  // A composite literal's field key is the library type's field, not the sibling declaration.
  assert.equal(goRefers('func main() { flows.Run(flows.Options{Limit: 10}) }', 'Limit'), false)
  assert.equal(goRefers('func main() { x := Limit; _ = map[int]int{Limit: 1} }', 'Limit'), true)
  // Dependencies as their own table, per target and inherited from the workspace; dev-dependencies aside.
  const manifest = [
    '[dependencies]',
    'shared = { workspace = true }',
    '[dependencies.ruby-support]',
    'path = "../ruby-support"',
    "[target.'cfg(unix)'.dependencies]",
    'unix-only = { path = "../unix-only" }',
    '[dev-dependencies]',
    'testing = { path = "../testing" }',
  ].join('\n')
  assert.deepEqual(
    rustPathDependencies('packages/extractors/x', manifest, '[workspace.dependencies]\nshared = { path = "packages/shared" }\n'),
    ['packages/shared', 'packages/extractors/ruby-support', 'packages/extractors/unix-only'],
  )
  // A test-only item before production code hides only itself.
  const code = rustCode(
    '#[cfg(test)]\nuse std::fs;\nmod detail;\n#[cfg(test)]\n#[allow(dead_code)]\nmod tests {\n  fn t() { {} }\n}\nfn after() {}\n',
  )
  assert.deepEqual(rustModules(code), ['detail'])
  assert.match(code, /fn after/u)
  assert.doesNotMatch(code, /fn t\(/u)
  assert.deepEqual(
    [...sdkSpecifiers([['packages/sdk/src/kit.ts', "export * from '@githubnext/projections-renderer-kit'\nimport x from 'react'\n"]])],
    ['@githubnext/projections-renderer-kit'],
  )
})

test('an entry may import only the SDK entries the SDK publishes, and a Go conformance test is an external package', () => {
  const files = {
    'packages/renderers/graph/src/main.tsx': "import {policy} from '@githubnext/projections-renderer-kit/policy'\nmount(policy)\n",
    'packages/renderers/graph/test/extend.test.mjs':
      "import test from 'node:test'\nimport {architecture} from '@githubnext/projections-sdk/kit'\ntest('extends', () => architecture.with([]))\n",
    'packages/renderers/graph/README.md': '# Graph\n\n## Extending\n',
  }
  const declaration = {
    library: '@githubnext/projections-sdk/kit',
    entry: 'packages/renderers/graph/src/main.tsx',
    composition: 'architecture.with',
    conformance: 'packages/renderers/graph/test/extend.test.mjs',
  }
  assert.deepEqual(
    check({builtIns: ['renderers/graph'], registry: {parts: {'renderers/graph': declaration}}, repo: repository(files), context}),
    [
      "renderers/graph: packages/renderers/graph/src/main.tsx imports @githubnext/projections-renderer-kit/policy, which @githubnext/projections-sdk doesn't publish",
    ],
  )
  const internal = {
    ...goFiles,
    'packages/extractors/sdk-go/flows/extend_test.go':
      'package flows\n\nimport "testing"\n\nfunc TestExtend(t *testing.T) { _ = append(Default(), nil) // flows.Default\n}\n',
  }
  assert.ok(
    run(internal, {parts: {'extractors/flows': goDeclaration}, pending: ['renderers/graph']}).some(problem =>
      problem.includes('from an external test package'),
    ),
  )
})

test('review regressions, round two: references after a colon, literals in Rust, SDK exports and the own entry', () => {
  // A case and a map key are references; only a struct literal's key names a field.
  assert.equal(goRefers('func f(x int) { switch x {\n\tcase Limit:\n\t} }', 'Limit'), true)
  assert.equal(goRefers('var m = map[int]int{Limit: 1}', 'Limit'), true)
  assert.equal(goRefers('var o = flows.Options{Name: "x", Limit: 1}', 'Limit'), false)
  assert.equal(goRefers('var o = []flows.Options{{Limit: 1}}', 'Limit'), false)
  // A `//` in a string and a `{` in a char are neither a comment nor a brace.
  const code = rustCode(
    '#[cfg(test)]\nconst URL: &str = "https://example.test";\nmod detail;\n#[cfg(test)]\nfn t() { let _ = \'{\'; }\nfn after() {}\n',
  )
  assert.deepEqual(rustModules(code), ['detail'])
  assert.match(code, /fn after/u)
  // An export of the SDK is public API; the built-in's own entry must be declared.
  const files = {
    'packages/renderers/graph/src/main.tsx': "import {mount} from '@githubnext/projections-sdk/kit'\nmount()\n",
    'packages/renderers/graph/test/extend.test.mjs':
      "import test from 'node:test'\nimport {architecture} from '@githubnext/projections-sdk/kit'\ntest('extends', () => architecture.with([]))\n",
    'packages/renderers/graph/README.md': '# Graph\n\n## Extending\n',
  }
  const declaration = {
    library: '@githubnext/projections-sdk/kit',
    entry: 'packages/renderers/graph/src/main.tsx',
    composition: 'architecture.with',
    conformance: 'packages/renderers/graph/test/extend.test.mjs',
  }
  const published = {...context, sdkBundled: new Set([...context.sdkBundled, '@githubnext/projections-sdk/kit'])}
  const checked = entry =>
    check({
      builtIns: ['renderers/graph'],
      registry: {parts: {'renderers/graph': {...declaration, entry}}},
      repo: repository(files),
      context: published,
    })
  assert.deepEqual(checked('packages/renderers/graph/src/main.tsx'), [])
  assert.deepEqual(checked('packages/renderers/graph/test/extend.test.mjs').slice(0, 1), [
    'renderers/graph: its entry must include packages/renderers/graph/src/main.ts or packages/renderers/graph/src/main.tsx, the code the catalog or the Inspector runs',
  ])
})

test('review regressions, round three: commented Cargo headers', () => {
  const manifest = [
    '[dependencies] # runtime',
    'private = { path = "../private" }',
    '[dev-dependencies] # tests only',
    'testing = { path = "../testing" }',
  ].join('\n')
  assert.deepEqual(rustPathDependencies('packages/extractors/x', manifest), ['packages/extractors/private'])
})

test('review regressions, round four: a Rust conformance test is an integration test', () => {
  const files = {
    'packages/extractors/core/Cargo.toml': '[package]\nname = "projections-core"\n',
    'packages/extractors/core/src/lib.rs':
      '//! Core.\npub fn default() {}\n#[test]\nfn t() { use crate as projections_core; projections_core::default(); }\n',
    'packages/extractors/core/tests/extend.rs': '#[test]\nfn extends() { projections_core::default(); }\n',
    'packages/extractors/flows/Cargo.toml':
      '[package]\nname = "projections-extractor-flows"\n\n[dependencies]\nprojections-core = { path = "../core" }\n',
    'packages/extractors/flows/src/lib.rs': '//! Flows.\npub fn collect() { projections_core::default() }\n',
    'packages/extractors/flows/README.md': '# Flows\n\n## Extending\n',
  }
  const declaration = conformance => ({
    library: 'packages/extractors/core',
    entry: 'packages/extractors/flows/src/lib.rs',
    composition: 'default()',
    conformance,
  })
  const checked = conformance =>
    check({
      builtIns: ['extractors/flows'],
      registry: {parts: {'extractors/flows': declaration(conformance)}},
      repo: repository(files),
      context,
    })
  assert.deepEqual(checked('packages/extractors/core/tests/extend.rs'), [])
  assert.ok(checked('packages/extractors/core/src/lib.rs').some(problem => problem.includes('an integration test in tests/ for Rust')))
})

test('the conformance test must use the composition in a test case, through the library: a mention is not enough', () => {
  const uses = 'has no test case that uses'
  // TypeScript: the composition through the library's import, in code a test case runs.
  const script = (text, composition = 'architecture.with') =>
    check({
      builtIns: ['renderers/graph'],
      registry: {
        parts: {
          'renderers/graph': {
            library: '@githubnext/projections-sdk/kit',
            entry: 'packages/renderers/graph/src/main.tsx',
            composition,
            conformance: 'packages/renderers/graph/test/extend.test.mjs',
          },
        },
      },
      repo: repository({
        'packages/renderers/graph/src/main.tsx': "import {mount} from '@githubnext/projections-sdk/kit'\nmount()\n",
        'packages/renderers/graph/test/extend.test.mjs': `import test from 'node:test'\n${text}`,
        'packages/renderers/graph/README.md': '# Graph\n\n## Extending\n',
      }),
      context: {...context, sdkBundled: new Set(['@githubnext/projections-sdk/kit'])},
    }).filter(problem => problem.includes('extend.test.mjs'))
  const kit = "import {architecture} from '@githubnext/projections-sdk/kit'\n"
  for (const passing of [
    `${kit}test('extends', () => architecture.with([]))\n`,
    "import {architecture as arch} from '@githubnext/projections-sdk/kit'\ntest('extends', () => arch.with([]))\n",
    "import * as sdk from '@githubnext/projections-sdk/kit'\ntest('extends', () => { sdk.architecture.with([]) })\n",
    `${kit}const extend = () => architecture.with([])\ntest('extends', () => { extend() })\n`,
    `${kit}function extend() { return architecture.with([]) }\ntest.describe('a convention', () => test('extends', extend))\n`,
    `${kit}function extend() { architecture.with([]) }\ntest('extends', extend)\ntest.skip('later', extend)\n`,
  ]) {
    assert.deepEqual(script(passing), [], passing)
  }
  for (const failing of [
    `${kit}test('extends', () => {})\n// architecture.with([])\n`,
    `${kit}test('extends', () => 'architecture.with([])')\n`,
    `${kit}function extend() { return architecture.with([]) }\ntest('extends', () => {})\n`,
    `${kit}architecture.with([])\ntest('extends', () => {})\n`,
    `${kit}test('extends', () => { const architecture = {with: () => []}; architecture.with([]) })\n`,
    `${kit}test('other', () => {})\ntest.skip('extends', () => architecture.with([]))\n`,
    "import {architecture} from './architecture.mjs'\ntest('extends', () => architecture.with([]))\n",
    `${kit}test('other', () => {})\ntest('extends', {skip: 'later'}, () => architecture.with([]))\n`,
    `${kit}test('other', () => {})\ntest.describe('a convention', () => architecture.with([]))\n`,
    `${kit}const built = architecture.with([])\ntest('extends', () => built)\n`,
  ]) {
    assert.ok(
      script(failing).some(problem => problem.includes(uses)),
      failing,
    )
  }
  // A type is erased: naming the composition in one, or through a type-only import, runs nothing.
  for (const failing of [
    "import type {architecture} from '@githubnext/projections-sdk/kit'\ntest('extends', () => { architecture })\n",
    `${kit}test('extends', () => { type T = typeof architecture })\n`,
  ]) {
    assert.ok(
      script(failing, 'architecture').some(problem => problem.includes(uses)),
      failing,
    )
  }
  assert.deepEqual(script(`${kit}test('extends', () => { architecture })\n`, 'architecture'), [])
  assert.ok(script(`${kit}architecture.with([])\n`).some(problem => problem.includes('is not a test')))

  // Go: flows.Default through the library's import, in a Test function or a function one calls.
  const go = text =>
    run(
      {...goFiles, 'packages/extractors/sdk-go/flows/extend_test.go': text},
      {parts: {'extractors/flows': goDeclaration}, pending: ['renderers/graph']},
    )
  const header = (alias = '') =>
    `package flows_test\n\nimport (\n\t"testing"\n\n\t${alias}"github.com/githubnext/projections/packages/extractors/sdk-go/flows"\n\tother "example.com/other"\n)\n\n`
  for (const passing of [
    `${header('f ')}func TestExtend(t *testing.T) { _ = f.Default() }\n`,
    `${header()}func compose() []flows.Pass {\n\treturn flows.Default()\n}\n\nfunc TestExtend(t *testing.T) { _ = compose() }\n`,
    `${header()}func Example() {\n\t_ = flows.Default()\n\t// Output:\n}\n`,
  ]) {
    assert.deepEqual(go(passing), [], passing)
  }
  for (const failing of [
    `${header()}func TestExtend(t *testing.T) {\n\t// flows.Default()\n}\n`,
    `${header()}func TestExtend(t *testing.T) { _ = "flows.Default()" }\n`,
    `${header()}func compose() { _ = flows.Default() }\n\nfunc TestExtend(t *testing.T) {}\n`,
    `${header()}func TestExtend(t *testing.T) { _ = other.Default() }\n`,
    `${header('f ')}func TestExtend(t *testing.T) { _ = flows.Default() }\n`,
    `${header()}func TestOther(t *testing.T) {}\n\nfunc Example() {\n\t_ = flows.Default()\n}\n`,
    `${header()}var _ = flows.Default\n\nfunc TestExtend(t *testing.T) {\n\tflows := struct{ Default func() }{func() {}}\n\tflows.Default()\n}\n`,
    `${header()}func TestOther(t *testing.T) {}\n\nfunc Testify(t *testing.T) { _ = flows.Default() }\n`,
    `${header()}func compose() { _ = flows.Default() }\n\nfunc TestExtend(t *testing.T) {\n\tcompose := func() {}\n\tcompose()\n}\n`,
  ]) {
    assert.ok(
      go(failing).some(problem => problem.includes(uses)),
      failing,
    )
  }

  // go test runs only _test.go files.
  const notTest = run(
    {...goFiles, 'packages/extractors/sdk-go/flows/extend.go': goFiles['packages/extractors/sdk-go/flows/extend_test.go']},
    {
      parts: {'extractors/flows': {...goDeclaration, conformance: 'packages/extractors/sdk-go/flows/extend.go'}},
      pending: ['renderers/graph'],
    },
  )
  assert.ok(notTest.some(problem => problem.includes('is not a test')))

  // Rust: default() through the library crate, by path, alias or `use`, in a #[test] function or one it calls.
  const rust = text =>
    check({
      builtIns: ['extractors/flows'],
      registry: {
        parts: {
          'extractors/flows': {
            library: 'packages/extractors/core',
            entry: 'packages/extractors/flows/src/lib.rs',
            composition: 'default()',
            conformance: 'packages/extractors/core/tests/extend.rs',
          },
        },
      },
      repo: repository({
        'packages/extractors/core/Cargo.toml': '[package]\nname = "projections-core"\n',
        'packages/extractors/core/src/lib.rs': '//! Core.\npub fn default() {}\n',
        'packages/extractors/core/tests/extend.rs': text,
        'packages/extractors/flows/Cargo.toml':
          '[package]\nname = "projections-extractor-flows"\n\n[dependencies]\nprojections-core = { path = "../core" }\n',
        'packages/extractors/flows/src/lib.rs': '//! Flows.\npub fn collect() { projections_core::default() }\n',
        'packages/extractors/flows/README.md': '# Flows\n\n## Extending\n',
      }),
      context,
    })
  for (const passing of [
    'use projections_core as core;\n\n#[test]\nfn extends() { core::default(); }\n',
    'use projections_core::{default as base};\n\nfn compose() { base() }\n\n#[test]\nfn extends() { compose(); }\n',
    'use projections_core::flows::default as base;\n\n#[test]\nfn extends() { base(); }\n',
    'use projections_core::flows;\n\n#[cfg(test)]\n#[test]\nfn extends() { flows::default(); }\n',
  ]) {
    assert.deepEqual(rust(passing), [], passing)
  }
  for (const failing of [
    '#[test]\nfn extends() { /* projections_core::default() */ }\n',
    'fn unused() { projections_core::default(); }\n\n#[test]\nfn extends() {}\n',
    'use projections_core::default;\n\n#[test]\nfn extends() { let _ = "default()"; }\n',
    '#[test]\nfn other() {}\n\n#[test]\n#[ignore]\nfn extends() { projections_core::default(); }\n',
    'use projections_core::default;\n\n#[test]\nfn extends() {\n    fn default() {}\n    default();\n}\n',
    'use projections_core as core;\n\n#[test]\nfn extends() {\n    use other_crate as core;\n    core::default();\n}\n',
    'fn compose() { projections_core::default(); }\n\n#[test]\nfn extends() {\n    let compose = || {};\n    compose();\n}\n',
  ]) {
    assert.ok(
      rust(failing).some(problem => problem.includes(uses)),
      failing,
    )
  }
})

/**
 * A shallow CI checkout for baseRevision: HEAD is `head`, with no parent or merge base until a fetch brings one.
 * `commits` are those a fetch of each argument brings (`HEAD^` resolves once `head` is fetched at depth 2), and
 * `calls` records each Git command.
 */
function shallow(head, {commits = {}, tip = ''} = {}) {
  const known = new Set()
  const calls = []
  let fetchHead = ''
  const git = (...args) => {
    calls.push(args.join(' '))
    const [command, ...rest] = args
    if (command === 'rev-parse' && rest[0] === 'HEAD') return {ok: true, output: head}
    if (command === 'fetch') {
      const target = rest.at(-1)
      if (target === 'main') fetchHead = tip
      else if (target === head && rest.includes('--depth=2')) known.add('HEAD^')
      else if (commits[target]) known.add(`${target}^{commit}`)
      return {ok: true, output: ''}
    }
    if (command === 'rev-parse') {
      const name = rest.at(-1)
      if (name === 'FETCH_HEAD' && fetchHead) return {ok: true, output: fetchHead}
      if (known.has(name)) return {ok: true, output: name === 'HEAD^' ? commits['HEAD^'] : commits[name.slice(0, -'^{commit}'.length)]}
      return {ok: false, output: ''}
    }
    return {ok: false, output: ''}
  }
  return {git, calls}
}

test('a push compares with the commit it moved the branch from, never the live tip', () => {
  const before = 'b'.repeat(40)
  const {git, calls} = shallow('h'.repeat(40), {commits: {[before]: before}, tip: 't'.repeat(40)})
  const environment = {CI: 'true', GITHUB_EVENT_NAME: 'push', GITHUB_EVENT_PATH: '/event.json'}
  const revision = baseRevision(git, [], environment, () => JSON.stringify({before}))
  assert.equal(revision, before)
  assert.ok(calls.includes(`fetch --no-tags --depth=1 origin ${before}`), calls.join('\n'))
  assert.ok(!calls.some(call => call.endsWith('origin main')), 'the live tip is never fetched')
})

test("a push that created its branch, or a run with no push, compares with HEAD's parent", () => {
  const head = 'h'.repeat(40)
  const parent = 'p'.repeat(40)
  for (const [event, payload] of [
    ['push', {before: '0'.repeat(40)}],
    ['schedule', {}],
    ['workflow_dispatch', undefined],
  ]) {
    const {git, calls} = shallow(head, {commits: {'HEAD^': parent}, tip: 't'.repeat(40)})
    const environment = {CI: 'true', GITHUB_EVENT_NAME: event, GITHUB_EVENT_PATH: '/event.json'}
    const read = () => (payload ? JSON.stringify(payload) : 'not json')
    assert.equal(baseRevision(git, [], environment, read), parent, event)
    assert.ok(calls.includes(`fetch --no-tags --depth=2 origin ${head}`), calls.join('\n'))
    assert.ok(!calls.some(call => call.endsWith('origin main')), event)
  }
})

test('a pull request compares with the base its merge commit has, never a live tip that moved on since', () => {
  const head = 'h'.repeat(40)
  const base = 'p'.repeat(40)
  for (const event of ['pull_request', 'merge_group']) {
    const {git, calls} = shallow(head, {commits: {'HEAD^': base}, tip: 't'.repeat(40)})
    assert.equal(baseRevision(git, [], {CI: 'true', GITHUB_EVENT_NAME: event, GITHUB_BASE_REF: 'main'}), base, event)
    assert.ok(!calls.some(call => call.endsWith('origin main')), `${event}: the live tip is never fetched`)
  }
})

test("a pull request without its merge commit's parent compares with its base branch's tip; --base and a local merge base still win", () => {
  const tip = 't'.repeat(40)
  const {git} = shallow('h'.repeat(40), {tip})
  assert.equal(baseRevision(git, [], {CI: 'true', GITHUB_EVENT_NAME: 'pull_request', GITHUB_BASE_REF: 'main'}), tip)
  assert.equal(baseRevision(git, ['--base', 'abc'], {CI: 'true', GITHUB_EVENT_NAME: 'push'}), 'abc')
  assert.equal(baseRevision(shallow('h'.repeat(40), {tip}).git, [], {}), '', 'outside CI nothing is fetched')
  const local = (...args) => (args[0] === 'merge-base' ? {ok: true, output: 'm'.repeat(40)} : {ok: true, output: 'h'.repeat(40)})
  assert.equal(baseRevision(local, [], {CI: 'true', GITHUB_EVENT_NAME: 'push'}), 'm'.repeat(40))
})
