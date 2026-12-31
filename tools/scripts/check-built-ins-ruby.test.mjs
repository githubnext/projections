import assert from 'node:assert/strict'
import test from 'node:test'
import {check} from './check-built-ins.mjs'
import {rubyCode, rubyMethods, rubyRequires} from './check-built-ins/ruby.mjs'
import {stageFindings} from './check-built-ins/stages.mjs'

/** An in-memory repository of `files` (path to text). */
function repository(files) {
  return {
    read: path => files[path],
    list: directory => {
      const names = Object.keys(files)
        .filter(path => files[path] !== undefined && path.startsWith(`${directory}/`) && !path.slice(directory.length + 1).includes('/'))
        .map(path => path.slice(directory.length + 1))
      return names.length ? names : undefined
    },
    directories: directory => [
      ...new Set(
        Object.keys(files)
          .filter(path => files[path] !== undefined && path.startsWith(`${directory}/`) && path.slice(directory.length + 1).includes('/'))
          .map(path => path.slice(directory.length + 1).split('/')[0]),
      ),
    ],
  }
}

const extractors = 'packages/extractors/sdk-ruby'
const gem = `${extractors}/shop`
const library = `${gem}/lib/githubnext/projections/shop/schema`
const conformance = `${gem}/test/extend_test.rb`

/** The library's module, nested as a gem lays it out. */
const nested = body =>
  `# frozen_string_literal: true\n\nmodule GitHubNext\n  module Projections\n    module Shop\n      # The shop's schema.\n      module Schema\n${body}      end\n    end\n  end\nend\n`

/** A Ruby built-in with public parts: a Rust runner, a module of a gem, a one-line program and an extension test. */
const files = {
  [`${extractors}/lib/githubnext/projections.rb`]: '# The SDK.\nmodule GitHubNext\nend\n',
  [`${gem}/githubnext-projections-shop.gemspec`]:
    'Gem::Specification.new do |gem|\n  gem.files = Dir["lib/**/*.rb", "README.md"].sort\nend\n',
  [`${gem}/README.md`]: '# Shop\n',
  [`${gem}/lib/githubnext/projections/shop.rb`]: '# The shop.\nrequire_relative "shop/schema"\n',
  [`${library}.rb`]: nested(
    '        STAGE_TABLES = "shop/tables"\n\n        module_function\n\n        def tables\n          Stage.new(STAGE_TABLES) { |database| database }\n        end\n\n        def defaults(options)\n          Pipeline.new([tables])\n        end\n\n        def run(&compose)\n          Projections.run { |request| request.definition["inputs"] }\n        end\n',
  ),
  [`${library}/options.rb`]: nested('        def options(definition)\n          definition["inputs"]\n        end\n'),
  [`${extractors}/cmd/shop/main.rb`]:
    '# The shop built-in.\n\nrequire "githubnext/projections/shop"\n\nGitHubNext::Projections::Shop::Schema.run\n',
  [conformance]:
    'require_relative "test_helper"\nrequire "githubnext/projections/shop"\n\nclass ExtendTest < Minitest::Test\n  Projections = GitHubNext::Projections\n  Schema = Projections::Shop::Schema\n\n  def self.compose(options)\n    Schema.defaults(options).after(Schema::STAGE_TABLES, Projections::Stage.new("mine") { nil })\n  end\n\n  def test_extends\n    assert ExtendTest.compose(nil)\n  end\nend\n',
  'packages/extractors/shop/Cargo.toml':
    '[package]\nname = "projections-extractor-shop"\n\n[dependencies]\nprojections-extractor-ruby-support = { path = "../ruby-support" }\nprojections-extractor-sdk = { path = "../sdk" }\n',
  'packages/extractors/shop/src/lib.rs': '//! Shop.\npub fn collect() {}\n',
  'packages/extractors/shop/README.md': '# Shop\n\n## Extending\n\nCompose defaults.\n',
}

const declaration = {
  library,
  entry: ['packages/extractors/shop/src/lib.rs', `${extractors}/cmd/shop/main.rb`],
  runtime: 'packages/extractors/ruby-support',
  composition: 'defaults',
  conformance,
}

const run = (changed, declared = declaration) =>
  check({
    builtIns: ['extractors/shop'],
    registry: {parts: {'extractors/shop': declared}, pending: []},
    repo: repository({...files, ...changed}),
    context: {sdkExports: {}},
  })

const includes = (problems, expected) =>
  assert.ok(
    problems.some(problem => problem.includes(expected)),
    `${expected}\n${problems.join('\n')}`,
  )

test('a Ruby built-in with public parts passes every check', () => {
  assert.deepEqual(run({}), [])
})

test('a Ruby library is a documented, public module of a shipped gem in the Ruby extractors, defining something', () => {
  const problems = run({
    [`${gem}/githubnext-projections-shop.gemspec`]: 'Gem::Specification.new do |gem|\n  gem.files = ["README.md"]\nend\n',
    [`${gem}/README.md`]: undefined,
    [`${library}.rb`]: 'module GitHubNext\n  module Schema\n    private_constant :Schema\n  end\nend\n',
  })
  for (const expected of [
    "doesn't ship lib/**/*.rb",
    'has no README.md',
    'has no comment documenting',
    'a private constant',
    'exports nothing',
  ]) {
    includes(problems, expected)
  }
  includes(run({[`${library}.rb`]: '# A file.\nputs 1\n'}), 'declares no module of its name')
  const outside = 'packages/extractors/shop-ruby/lib/shop'
  const outsideProblems = run({[`${outside}.rb`]: '# Shop.\nmodule Shop\nend\n'}, {...declaration, library: outside})
  includes(outsideProblems, `isn't in ${extractors}`)
  includes(outsideProblems, "is in no gem's lib/")
})

test('a Ruby entry requires only its library and the SDK, nothing relative, and has no code beside it', () => {
  const problems = run({
    [`${extractors}/cmd/shop/main.rb`]:
      'require "json"\nrequire_relative "helpers"\nload "other.rb"\nrequire "githubnext/projections/missing"\nrequire "githubnext/projections/shop"\n\nGitHubNext::Projections::Shop::Schema.run\n',
    [`${extractors}/cmd/shop/helpers.rb`]: 'def helper; end\n',
  })
  for (const expected of [
    'requires json, which is neither its library nor public API',
    'loads helpers with require_relative',
    'loads other.rb with load',
    'requires githubnext/projections/missing, which is neither',
    'cmd/shop/helpers.rb is beside the entry',
  ]) {
    includes(problems, expected)
  }
  // A comment or a string isn't a require; the SDK's and the library's files are public.
  assert.deepEqual(
    run({
      [`${extractors}/cmd/shop/main.rb`]:
        '# require "json"\nputs "require \'json\'"\nrequire "githubnext/projections"\nrequire "githubnext/projections/shop/schema"\n\nGitHubNext::Projections::Shop::Schema.run\n',
    }),
    [],
  )
})

test('the Ruby conformance test uses the composition in code a test case runs, through the library, as an extension', () => {
  const uses = 'has no test case that uses'
  const extend = body => ({
    [conformance]: `require "githubnext/projections/shop"\n\nclass T < Minitest::Test\n  Schema = GitHubNext::Projections::Shop::Schema\n\n${body}end\n`,
  })
  // In a comment, a string, a method no test case calls, or a same-named module's: not used.
  for (const body of [
    '  def test_a\n    # Schema.defaults(nil)\n  end\n',
    '  def test_a\n    assert "Schema.defaults(nil)"\n  end\n',
    '  def unused\n    Schema.defaults(nil)\n  end\n\n  def test_a\n  end\n',
    '  def test_a\n    Other::Schema.defaults(nil)\n  end\n',
    '  def test_a\n    sql = <<~SQL\n      Schema.defaults(nil)\n    SQL\n  end\n',
  ]) {
    includes(run(extend(body)), uses)
  }
  // Only a Minitest class's test methods run, in a file named as a test.
  includes(
    run({[conformance]: 'class T\n  def test_a\n    GitHubNext::Projections::Shop::Schema.defaults(nil)\n  end\nend\n'}),
    'is not a test',
  )
  includes(run({[`${gem}/test/extend.rb`]: files[conformance]}, {...declaration, conformance: `${gem}/test/extend.rb`}), 'is not a test')
  // By its qualified name, an alias of it, or in a method a test calls, through self or its class, it counts.
  for (const body of [
    '  def test_a\n    GitHubNext::Projections::Shop::Schema.defaults(nil)\n  end\n',
    '  def composed\n    Schema.defaults(nil)\n  end\n\n  def test_a\n    composed\n  end\n',
    '  def self.composed\n    Schema.defaults(nil)\n  end\n\n  def test_a\n    T.composed\n  end\n',
  ]) {
    assert.deepEqual(
      run(extend(body)).filter(problem => problem.includes(uses)),
      [],
      body,
    )
  }
  // A test that doesn't require the library, or one inside it, isn't an extension.
  const extension = "doesn't use the built-in's library as an extension would"
  includes(run({[conformance]: files[conformance].replace('require "githubnext/projections/shop"\n', '')}), extension)
  const inside = `${library}/extend_test.rb`
  includes(run({[inside]: files[conformance]}, {...declaration, conformance: inside}), extension)
})

test("a Ruby library's stages have factories, and only its options module and run read the inputs", () => {
  const repo = changed => repository({...files, ...changed})
  assert.deepEqual(stageFindings(repo({}), library), {factories: [], options: []})
  const findings = stageFindings(
    repo({
      [`${library}/stages.rb`]: nested(
        '        STAGE_KEYS = "shop/keys"\n\n        def keys(request)\n          # request.inputs, in words\n          request.definition["inputs"]\n        end\n',
      ),
    }),
    library,
  )
  assert.equal(findings.factories.length, 1)
  assert.ok(findings.factories[0].startsWith('STAGE_KEYS has no exported factory'))
  assert.equal(findings.options.length, 1)
  assert.ok(findings.options[0].startsWith(`${library}/stages.rb:12 reads the definition's inputs (\`["inputs"]\`)`), findings.options[0])
})

test('Ruby source readers find code, not comments, strings or heredocs', () => {
  const source = [
    'require "a" # require "hidden"',
    'x = "require \'quoted\'"',
    'y = %w[require b]',
    'z = <<~TEXT',
    '  def hidden',
    '  end',
    'TEXT',
    '=begin',
    'def commented',
    '=end',
    'def f(a, b = ")")',
    '  a << b',
    'end',
    '',
    'class T',
    '  def self.g = 1',
    'end',
  ].join('\n')
  const code = rubyCode(source)
  assert.equal(code.split('\n').length, source.split('\n').length)
  assert.deepEqual(
    rubyRequires(source).map(({kind, path}) => [kind, path]),
    [['require', 'a']],
  )
  assert.deepEqual(
    rubyMethods(code).map(({name, singleton, body, indent}) => [name, singleton, body.replaceAll(/\s+/gu, ' ').trim(), indent]),
    [
      ['f', false, '(a, b = ) a << b end', 0],
      ['g', true, '= 1', 2],
    ],
  )
})
