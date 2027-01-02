import assert from 'node:assert/strict'
import test from 'node:test'
import {check} from './check-built-ins.mjs'
import {stageFindings} from './check-built-ins/stages.mjs'
import {swiftCode, swiftFunctions, swiftImports, swiftTestCases} from './check-built-ins/swift-code.mjs'

/** An in-memory repository of `files` (path to text). */
function repository(files) {
  const present = Object.keys(files).filter(path => files[path] !== undefined)
  return {
    read: path => files[path],
    list: directory => {
      const names = present
        .filter(path => path.startsWith(`${directory}/`) && !path.slice(directory.length + 1).includes('/'))
        .map(path => path.slice(directory.length + 1))
      return names.length ? names : undefined
    },
    directories: directory => [
      ...new Set(
        present
          .filter(path => path.startsWith(`${directory}/`) && path.slice(directory.length + 1).includes('/'))
          .map(path => path.slice(directory.length + 1).split('/')[0]),
      ),
    ],
  }
}

const root = 'packages/extractors/shop-swift'
const library = `${root}/Sources/ProjectionsShop`
const program = `${root}/Sources/ShopProgram/main.swift`
const tests = `${root}/Tests/ProjectionsShopTests`

/** A Swift built-in with public parts: a Rust runner, a library target, a one-line program and an extension test. */
const files = {
  [`${root}/Package.swift`]:
    '// swift-tools-version: 6.4\nimport PackageDescription\n\nlet package = Package(\n    name: "projections-shop",\n    products: [\n        .library(name: "ProjectionsShop", targets: ["ProjectionsShop"]),\n        .executable(name: "shop", targets: ["ShopProgram"]),\n    ],\n    targets: []\n)\n',
  [`${root}/README.md`]: '# Shop\n',
  [`${library}/Shop.swift`]:
    'import ProjectionsExtractor\n\n/// The shop.\npublic enum Shop {\n    public static let stageItems = "shop/items"\n\n    public static func items() -> Stage<Int> {\n        Stage(stageItems) { _ in }\n    }\n\n    public static func defaults(_ options: Int) throws -> Pipeline<Int> {\n        try Pipeline([items()])\n    }\n}\n',
  [program]: 'import ProjectionsShop\n\nShop.run(Shop.defaults)\n',
  [`${tests}/ExtendTests.swift`]:
    'import ProjectionsShop\nimport Testing\n\n@Suite struct ExtendTests {\n    @Test func extends() throws {\n        _ = try compose()\n    }\n\n    static func compose() throws -> Pipeline<Int> {\n        try Shop.defaults(0)\n    }\n}\n',
  'packages/extractors/shop/Cargo.toml':
    '[package]\nname = "projections-extractor-shop"\n\n[dependencies]\nprojections-extractor-sdk = { path = "../sdk" }\n',
  'packages/extractors/shop/src/lib.rs': '//! Shop.\npub fn collect() {}\n',
  'packages/extractors/shop/README.md': '# Shop\n\n## Extending\n\nCompose Shop.defaults.\n',
}

const declaration = {
  library,
  entry: ['packages/extractors/shop/src/lib.rs', program],
  composition: 'Shop.defaults',
  conformance: `${tests}/ExtendTests.swift`,
}

const run = (changed, declared = declaration) =>
  check({
    builtIns: ['extractors/shop'],
    registry: {parts: {'extractors/shop': declared}, pending: []},
    repo: repository({...files, ...changed}),
    context: {sdkExports: {}},
  })

test('a Swift built-in with public parts passes every check', () => {
  assert.deepEqual(run({}), [])
})

test('a Swift library is a documented library product with a public declaration, not a program', () => {
  const problems = run({
    [`${root}/Package.swift`]: 'import PackageDescription\n// .library(name: "ProjectionsShop", targets: ["ProjectionsShop"])\n',
    [`${root}/README.md`]: undefined,
    [`${library}/Shop.swift`]: 'enum Shop {}\n',
    [`${library}/main.swift`]: 'print("hello")\n',
  })
  for (const expected of ['has no library product of ProjectionsShop', 'has no README.md', 'exports nothing', 'main.swift is a program']) {
    assert.ok(
      problems.some(problem => problem.includes(expected)),
      expected,
    )
  }
})

test('a Swift entry imports only public API, in a target of its own that holds only its entries', () => {
  const problems = run({
    [program]: 'import Foundation\nimport ProjectionsExtractor\nimport Yams\n@testable import ProjectionsShop\n\nShop.run(Shop.defaults)\n',
    [`${root}/Sources/ShopProgram/Helpers.swift`]: 'enum Helpers {}\n',
  })
  assert.ok(problems.some(problem => problem.includes('imports Yams, which is neither its library nor public API')))
  assert.ok(problems.some(problem => problem.includes('imports @testable ProjectionsShop')))
  assert.ok(!problems.some(problem => problem.includes('imports Foundation') || problem.includes('imports ProjectionsExtractor')))
  assert.ok(problems.some(problem => problem.includes('ShopProgram/Helpers.swift is compiled into the entry')))
  const inside = run(
    {[`${library}/main.swift`]: 'Shop.run(Shop.defaults)\n'},
    {...declaration, entry: [declaration.entry[0], `${library}/main.swift`]},
  )
  assert.ok(inside.some(problem => problem.includes("is in its library's target ProjectionsShop")))
})

test('the Swift conformance test uses the composition in code a test case runs, through the library, without @testable', () => {
  const uses = 'has no test case that uses'
  const extend = body => ({[`${tests}/ExtendTests.swift`]: `import ProjectionsShop\nimport Testing\n\n${body}`})
  // In a comment, a string, a function no test case calls, a disabled test case, or shadowed by a local: not used.
  for (const body of [
    'struct T {\n    @Test func a() {} // Shop.defaults\n}\n',
    'struct T {\n    @Test func a() {\n        _ = "Shop.defaults(0)"\n        _ = #"Shop.defaults"#\n    }\n}\n',
    'struct T {\n    @Test func a() {}\n\n    static func unused() throws { _ = try Shop.defaults(0) }\n}\n',
    'struct T {\n    @Test func a() {}\n\n    @Test(.disabled("later")) func b() throws {\n        _ = try Shop.defaults(0)\n    }\n}\n',
    // A test of a disabled suite, nested suites' too, never runs.
    '@Suite(.disabled("later")) struct T {\n    @Test func b() throws {\n        _ = try Shop.defaults(0)\n    }\n}\n\nstruct U {\n    @Test func a() {}\n}\n',
    '@Suite(.tags(.x), .disabled("later"))\nstruct T {\n    struct U {\n        @Test func b() throws { _ = try Shop.defaults(0) }\n    }\n}\n\n@Test func a() {}\n',
    'struct T {\n    @Test func a() throws {\n        let Shop = Other()\n        _ = try Shop.defaults(0)\n    }\n}\n',
    // The library's `Shop.items()` isn't the file's own `items`, which uses the composition but no test case calls.
    'struct T {\n    @Test func a() { _ = Shop.items() }\n\n    static func items() throws { _ = try Shop.defaults(0) }\n}\n',
  ]) {
    assert.ok(
      run(extend(body)).some(problem => problem.includes(uses)),
      body,
    )
  }
  assert.ok(
    run(extend('struct T {\n    func a() throws { _ = try Shop.defaults(0) }\n}\n')).some(problem => problem.includes('is not a test')),
  )
  // Through a function a test case calls with `Self.`, it counts; with `@testable`, it isn't an extension.
  assert.deepEqual(
    run(
      extend(
        'struct T {\n    @Test func a() throws { _ = try Self.b() }\n\n    static func b() throws -> Pipeline<Int> { try Shop.defaults(0) }\n}\n',
      ),
    ),
    [],
  )
  const testable = run({
    [`${tests}/ExtendTests.swift`]:
      '@testable import ProjectionsShop\nimport Testing\n\nstruct T {\n    @Test func a() throws { _ = try Shop.defaults(0) }\n}\n',
  })
  assert.ok(testable.some(problem => problem.includes("doesn't use the built-in's library as an extension would")))
})

test('a nested Swift type shadows the library only inside its enclosing scope', () => {
  const fixture = 'struct Fixture { struct Shop {} }'
  const checkBody = body => run({[declaration.conformance]: `import ProjectionsShop\nimport Testing\n${fixture}\n${body}`})
  const unused = 'func items() throws { _ = try ProjectionsShop.Shop.defaults(0) }'
  const problems = checkBody(`@Test func a() { _ = Shop.items() }\n${unused}`)
  assert.ok(problems.some(problem => problem.includes('has no test case that uses')))
  assert.deepEqual(checkBody('@Test func a() throws { _ = try Shop.defaults(0) }'), [])
  const nested = 'struct T { struct Shop { static func defaults(_ n: Int) {} }\n@Test func a() { Shop.defaults(0) } }'
  assert.ok(checkBody(nested).some(problem => problem.includes('has no test case that uses')))
  const local =
    'struct T { struct Shop { static func compose() throws { try ProjectionsShop.Shop.defaults(0) } }\n@Test func a() throws { try Shop.compose() } }'
  assert.deepEqual(checkBody(local), [])
  assert.deepEqual(checkBody('@Test func a() throws { func helper() throws { _ = try Shop.defaults(0) }\ntry helper() }'), [])
})

test('a Swift test can reach a composition through a member added in an extension', () => {
  const source = `import ProjectionsShop
import Testing
extension Shop { static func compose() throws { _ = try Shop.defaults(0) } }
@Test func a() throws { try Shop.compose() }`
  assert.deepEqual(run({[declaration.conformance]: source}), [])
  // Extending the library with one member doesn't make its other members local helpers.
  const other = `${source.replace('try Shop.compose()', 'Shop.items()')}\nfunc items() throws { try Shop.defaults(0) }`
  assert.ok(run({[declaration.conformance]: other}).some(problem => problem.includes('has no test case that uses')))
})

test('a call to a Swift extension method does not reach a free function of the same name', () => {
  const source = `import ProjectionsShop
import Testing
extension Shop { static func compose() {} }
func compose() throws { _ = try Shop.defaults(0) }
@Test func a() { Shop.compose() }`
  assert.ok(run({[declaration.conformance]: source}).some(problem => problem.includes('has no test case that uses')))
})

test('a Swift extension sees the nested types of the type it extends', () => {
  const source = `import ProjectionsShop
import Testing
struct Fixture { struct Shop { static func defaults(_ n: Int) {} } }
extension Fixture { @Test func a() { Shop.defaults(0) } }`
  assert.ok(run({[declaration.conformance]: source}).some(problem => problem.includes('has no test case that uses')))
})

const checkSwift = body => run({[declaration.conformance]: `import ProjectionsShop\nimport Testing\n${body}`})

test('a qualified Swift extension sees the nested type it shadows the library with', () => {
  const problems = checkSwift(`struct Fixture { struct Helpers { enum Shop { static func defaults(_ n: Int) {} } } }
extension Fixture.Helpers { @Test func a() { Shop.defaults(0) } }`)
  assert.ok(problems.some(problem => problem.includes('has no test case that uses')))
})

test('a brace in a Swift regex literal does not close the enclosing type', () => {
  const problems = checkSwift(`struct Fixture {
    enum Shop { static func defaults(_ n: Int) {} }
    func unused() { _ = #/[}]/# }
    @Test func a() { Shop.defaults(0) }
}`)
  assert.ok(problems.some(problem => problem.includes('has no test case that uses')))
})

test('a Swift call does not reach an overload with a different argument count', () => {
  const helpers = `extension Shop {
    static func compose() {}
    static func compose(_ n: Int) throws { _ = try Shop.defaults(n) }
}`
  const problems = checkSwift(`${helpers}\n@Test func a() { Shop.compose() }`)
  assert.ok(problems.some(problem => problem.includes('has no test case that uses')))
  assert.deepEqual(checkSwift(`${helpers}\n@Test func a() throws { try Shop.compose(max(0, 1)) }`), [])
})

test('a Swift class method belongs to its enclosing class', () => {
  const source = `class Helpers { class func compose() throws { _ = try Shop.defaults(0) } }
@Test func a() throws { try Helpers.compose() }`
  assert.deepEqual(checkSwift(source), [])
})

test('a Swift test can reach a helper through a nested type', () => {
  const source = `enum Fixture { enum Helpers { static func compose() throws { _ = try Shop.defaults(0) } } }
@Test func a() throws { try Fixture.Helpers.compose() }`
  assert.deepEqual(checkSwift(source), [])
})

test('a Swift test can reach a protocol extension through a conforming type', () => {
  const source = `protocol Fixture {}
extension Fixture { static func compose() throws { _ = try Shop.defaults(0) } }
enum Helpers: Fixture {}
@Test func a() throws { try Helpers.compose() }`
  assert.deepEqual(checkSwift(source), [])
  const unrelated = source.replace('Helpers: Fixture', 'Helpers')
  assert.ok(checkSwift(unrelated).some(problem => problem.includes('has no test case that uses')))
})

test('a Swift library builds each stage it names with a factory, and reads the inputs only in its options', () => {
  const repo = repository({
    ...files,
    [`${library}/Shop.swift`]:
      'public enum Shop {\n    public static let stageItems = "shop/items"\n    public static let stagePrices = "shop/prices"\n\n    public static func items() -> Stage<Int> {\n        Stage(stageItems) { _ in }\n    }\n\n    static func run() { _ = request.inputs }\n}\n',
    [`${library}/Prices.swift`]: 'enum Prices {\n    static func read(_ definition: JSONObject) { _ = definition["inputs"] }\n}\n',
    [`${library}/Options.swift`]: 'struct Options {\n    init(_ definition: JSONObject) { _ = definition["inputs"] }\n}\n',
  })
  const findings = stageFindings(repo, library)
  assert.deepEqual(
    findings.factories.map(problem => problem.split(' ')[0]),
    ['stagePrices'],
  )
  assert.deepEqual(
    findings.options.map(problem => problem.split(' ')[0]),
    [`${library}/Prices.swift:2`],
  )
})

test("Swift code is read without its comments and literals, and its imports' modules", () => {
  const code = swiftCode(
    'let a = "x // y" /* /* nested */ */\nlet b = #"raw "quote" \\(c)"#\nlet c = """\n  import Hidden\n  """\nimport Real\n',
  )
  assert.ok(!code.includes('nested') && !code.includes('quote') && !code.includes('Hidden'))
  assert.deepEqual(
    swiftImports(code).map(({module}) => module),
    ['Real'],
  )
})

test("Swift code keeps its offsets past astral characters, and its interpolations' expressions", () => {
  const source = 'let a = 1 // 😀\nlet b = "x \\(request.inputs) \\(f("y, \\(g(z))")) w"\nlet c = #"\\#(raw) \\(not)"#\n'
  const code = swiftCode(source)
  assert.equal(code.length, source.length)
  assert.equal(code.indexOf('let b'), source.indexOf('let b'))
  assert.ok(code.includes('request.inputs') && code.includes('g(z)') && code.includes('raw'))
  assert.ok(!code.includes('x ') && !code.includes('y,') && !code.includes('not') && !code.includes(' w'))
})

test('Swift test cases keep their @Test whatever traits it has, and a disabled one is none', () => {
  const code = swiftCode(
    '@Test(.tags(.integration)) func tagged() {}\n@Test(.enabled(if: true)) func enabled() {}\n@Test(.tags(.x), .disabled("later")) func later() {}\n@Test func plain() {}\n',
  )
  assert.deepEqual(
    swiftTestCases(swiftFunctions(code)).map(({name}) => name),
    ['tagged', 'enabled', 'plain'],
  )
  // A condition that may stop it makes it none: only `.disabled(if: false)` and `.enabled(if: true)` always run.
  const conditions = swiftCode(
    [
      '@Test(.enabled(if: true)) func on() {}',
      '@Test(.enabled(if: false)) func off() {}',
      '@Test(.disabled(if: false, "never")) func runs() {}',
      '@Test(.disabled(if: true)) func stopped() {}',
      '@Test(.enabled(if: isCI)) func maybe() {}',
      '@Test(.disabled("flaky") { isCI }) func closure() {}',
      '@Suite(.enabled(if: false)) struct Off { @Test func inside() {} }',
      '@Suite(.disabled(if: false)) struct On { @Test func kept() {} }',
    ].join('\n'),
  )
  assert.deepEqual(
    swiftTestCases(swiftFunctions(conditions)).map(({name}) => name),
    ['on', 'runs', 'kept'],
  )
  const suites = swiftCode(
    '@Suite(.disabled("later")) struct Off {\n    @Test func off() {}\n    struct Nested { @Test func nested() {} }\n}\n@Suite(.tags(.x)) struct On { @Test func on() {} }\n@Test func after() {}\n',
  )
  assert.deepEqual(
    swiftTestCases(swiftFunctions(suites)).map(({name}) => name),
    ['on', 'after'],
  )
})

test("Swift code skips an interpolation's comments, and reads imports after attributes and access levels", () => {
  const code = swiftCode('let a = "\\(/* ) */ request.inputs)"\n')
  assert.ok(code.includes('request.inputs'))
  assert.deepEqual(
    swiftImports(swiftCode('internal import Yams\n@preconcurrency import Foundation\n@testable import Mine\npublic import Other\n')),
    [
      {module: 'Yams', testable: false},
      {module: 'Foundation', testable: false},
      {module: 'Mine', testable: true},
      {module: 'Other', testable: false},
    ],
  )
  assert.deepEqual(
    swiftImports(swiftCode('import Foundation; import PrivateHelper\n')).map(({module}) => module),
    ['Foundation', 'PrivateHelper'],
  )
})
