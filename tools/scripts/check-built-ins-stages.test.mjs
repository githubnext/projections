import assert from 'node:assert/strict'
import test from 'node:test'
import {check, stageFindings, stagesFile, stagesProblems} from './check-built-ins.mjs'
import {rustLibraryCode} from './check-built-ins/stages-rust.mjs'

/** An in-memory repository of `files` (path to text). */
function repository(files) {
  const under = directory => Object.keys(files).filter(path => path.startsWith(`${directory}/`))
  return {
    read: path => files[path],
    list: directory => {
      const names = under(directory)
        .map(path => path.slice(directory.length + 1))
        .filter(name => !name.includes('/'))
      return names.length ? names : undefined
    },
    directories: directory => [
      ...new Set(
        under(directory)
          .map(path => path.slice(directory.length + 1))
          .filter(name => name.includes('/'))
          .map(name => name.split('/')[0]),
      ),
    ],
  }
}

const crate = 'packages/extractors/tables'
const manifest = {[`${crate}/Cargo.toml`]: '[package]\nname = "projections-extractor-tables"\n'}

/** A Rust library: two stage names, each with a factory, and its inputs read in its options module only. */
const rustFiles = {
  ...manifest,
  [`${crate}/src/lib.rs`]: [
    '//! Tables.',
    'mod options;',
    'mod stages;',
    'pub use options::{Options, options};',
    'pub use stages::{STAGE_COLUMNS, STAGE_TABLES, Stage, columns, defaults, tables};',
    '',
    'pub fn collect(cx: &Context) -> Result<Value> {',
    '    let options = options(cx.definition())?;',
    '    run(defaults(&options))',
    '}',
  ].join('\n'),
  [`${crate}/src/options.rs`]: [
    'pub struct Options { pub prefix: String }',
    'pub fn options(definition: &Value) -> Result<Options> {',
    '    Ok(Options { prefix: input(definition, "prefix", Some("t_"))?.to_owned() })',
    '}',
  ].join('\n'),
  [`${crate}/src/stages.rs`]: [
    'pub const STAGE_TABLES: &str = "tables/tables";',
    'pub const STAGE_COLUMNS: &\'static str = "tables/columns";',
    '/// The tables stage, keeping the names `prefix` starts.',
    'pub fn tables(prefix: String) -> Stage {',
    '    Stage::new(STAGE_TABLES, move |state| { state.keep(&prefix); Ok(()) })',
    '}',
    'pub fn columns() -> pipeline::Stage<Tables> {',
    '    Stage::new(STAGE_COLUMNS, |state| Ok(()))',
    '}',
    'pub fn defaults(options: &Options) -> Pipeline {',
    '    Pipeline::from(vec![tables(options.prefix.clone()), columns()])',
    '}',
  ].join('\n'),
}

const declared = {'extractors/tables': {library: [crate]}}
const pendingNone = {factories: [], options: []}

test('a Rust library with a factory per stage, and its inputs read in options, follows both rules', () => {
  assert.deepEqual(stageFindings(repository(rustFiles), crate), {factories: [], options: []})
  assert.deepEqual(stagesProblems(repository(rustFiles), declared, pendingNone), [])
})

test('a stage name without a public factory that names it breaks rule (e)', () => {
  const stages = `${crate}/src/stages.rs`
  const variants = {
    // Built inline in the default pipeline, as a closure: no factory.
    inline: rustFiles[stages].replace(/pub fn columns[\s\S]*?\n\}\n/u, ''),
    // A crate-private function isn't public API.
    private: rustFiles[stages].replace('pub fn columns', 'pub(crate) fn columns'),
    // A function returning something else, such as the pipeline, isn't a factory.
    pipeline: rustFiles[stages].replace('pub fn columns() -> pipeline::Stage<Tables>', 'pub fn columns() -> Pipeline'),
    // A name in a string or a comment isn't code.
    string: rustFiles[stages].replace('Stage::new(STAGE_COLUMNS,', 'Stage::new("STAGE_COLUMNS", // STAGE_COLUMNS\n'),
    // Test-only code isn't the library.
    test: rustFiles[stages].replace('pub fn columns', '#[cfg(test)]\npub fn columns'),
  }
  for (const [name, text] of Object.entries(variants)) {
    const findings = stageFindings(repository({...rustFiles, [stages]: text}), crate)
    assert.equal(findings.factories.length, 1, name)
    assert.match(findings.factories[0], /^STAGE_COLUMNS has no exported factory/u, name)
  }
})

test('reading the inputs outside the options module breaks rule (f), at its line', () => {
  const lib = `${crate}/src/lib.rs`
  const reads = {
    'definition()["inputs"]': 'let inputs = &cx.definition()["inputs"];',
    'definition["inputs"]': 'let prefix = definition["inputs"].get("prefix");',
    '["definition"]["inputs"]': 'let inputs = &request["definition"]["inputs"];',
    'definition().pointer("/inputs': 'let prefix = cx.definition().pointer("/inputs/prefix");',
    '.inputs()': 'let inputs = cx.inputs();',
    'input(': 'let prefix = input(cx.definition(), "prefix", None)?;',
    'projections_extractor_sdk::input(': 'let prefix = projections_extractor_sdk::input(definition, "prefix", None)?;',
  }
  for (const [text, line] of Object.entries(reads)) {
    const source = rustFiles[lib].replace('    run(defaults(&options))', `    ${line}\n    run(defaults(&options))`)
    const findings = stageFindings(repository({...rustFiles, [lib]: source}), crate)
    assert.equal(findings.options.length, 1, text)
    assert.ok(findings.options[0].startsWith(`${lib}:9 reads the definition's inputs (\`${text}`), findings.options[0])
  }
  // Not a read: a comment, a string, another value's `inputs` (rustdoc's), a test or a function named `input`.
  const quiet = [
    '// cx.definition()["inputs"]',
    'let note = r#"cx.definition()["inputs"]"#;',
    'let parameters = &declaration["inputs"];',
    'fn input(x: u8) -> u8 { x }',
    '#[cfg(test)]\nfn read() { let _ = cx.definition()["inputs"]; }',
  ]
  for (const line of quiet) {
    const source = rustFiles[lib].replace('    run(defaults(&options))', `    ${line}\n    run(defaults(&options))`)
    assert.deepEqual(stageFindings(repository({...rustFiles, [lib]: source}), crate).options, [], line)
  }
  // A module under options/ may read them too.
  const nested = {
    ...rustFiles,
    [`${crate}/src/options.rs`]: 'mod paths;\npub struct Options;',
    [`${crate}/src/options/paths.rs`]: 'pub fn paths(definition: &Value) { let _ = &definition["inputs"]; }',
  }
  assert.deepEqual(stageFindings(repository(nested), crate).options, [])
})

test('Rust library code keeps its lines and literals, without comments or tests', () => {
  const {masked, code} = rustLibraryCode('let a = "x{\n}"; // c\n#[cfg(test)]\nmod tests {\n  fn t() {}\n}\nlet b = v["inputs"];')
  assert.equal(code.split('\n').length, 7)
  assert.doesNotMatch(code, /x\{|mod tests|\/\/ c/u)
  assert.equal(code.split('\n')[6], 'let b = v["inputs"];')
  assert.doesNotMatch(masked, /x\{|"inputs"/u)
})

const sdkLibrary = '@githubnext/projections-sdk/extractors/demo'
const scriptFiles = {
  'packages/sdk/src/extractors/demo.ts': [
    "export * from './demo/pipeline.ts'",
    'export async function main(compose = defaults) {',
    '  const request = readRequest()',
    '  run(compose(options(request)))',
    '}',
  ].join('\n'),
  'packages/sdk/src/extractors/demo/pipeline.ts': [
    "export const DEMO = stageNames('demo', {",
    "  /** Reads the tables. */\n  TABLES: 'tables',",
    "  COLUMNS: 'columns',",
    '})',
    'export function tables(prefix: string): DemoStage {',
    '  return {name: DEMO.TABLES, run: context => context.keep(prefix)}',
    '}',
    'export const columns = (): Stage<Analysis> => ({name: DEMO.COLUMNS, run: () => undefined})',
    'export function defaults(options: Options): Pipeline<Analysis> {',
    '  return new Pipeline([tables(options.prefix), columns()])',
    '}',
  ].join('\n'),
  'packages/sdk/src/extractors/demo/options.ts': 'export const options = (request: Request) => ({prefix: request.inputs.prefix})',
  'packages/sdk/src/extractors/demo/main.ts': 'export const prefix = (request: Request) => request.inputs.prefix',
}

test('a TypeScript library: a stageNames object, an exported factory per stage, and inputs read in options or main', () => {
  assert.deepEqual(stageFindings(repository(scriptFiles), sdkLibrary), {factories: [], options: []})
  const pipeline = 'packages/sdk/src/extractors/demo/pipeline.ts'
  const inline = scriptFiles[pipeline].replace('export const columns = (): Stage<Analysis> =>', 'const columns = (): Stage<Analysis> =>')
  const analysis = 'packages/sdk/src/extractors/demo/analysis.ts'
  const findings = stageFindings(
    repository({
      ...scriptFiles,
      [pipeline]: inline,
      [analysis]:
        "const {prefix} = inputs(context)\nconst {inputs} = context\nconst given = definition['inputs']\nconst x = request.inputs",
    }),
    sdkLibrary,
  )
  assert.deepEqual(findings.factories, [
    'DEMO.COLUMNS has no exported factory: add a public function that returns the stage (decision 0019)',
  ])
  assert.deepEqual(
    findings.options.map(problem => problem.split(' reads')[0]),
    [1, 2, 3, 4].map(line => `${analysis}:${line}`),
  )
  // The SDK's own extractor module isn't a built-in's library: the stage rules don't read it.
  assert.equal(stageFindings(repository(scriptFiles), '@githubnext/projections-sdk/extractor'), undefined)
})

test('Go and C# libraries: stage constants, the factories that build them and their reads of the inputs', () => {
  const goLibrary = 'packages/extractors/sdk-go/demo'
  const goFiles = {
    [`${goLibrary}/stages.go`]: [
      'package demo',
      'const (',
      '\tStageTables = "demo/tables"',
      '\tStageColumns = "demo/columns"',
      ')',
      'func Tables(prefix string) Stage {',
      '\treturn Stage{Name: StageTables, Run: func(cx *Context) error { return nil }}',
      '}',
      'func (s Stage) Columns() Stage { return Stage{Name: StageColumns} }',
      'func Read(request *extractor.Request) { _ = request.DecodeInputs(&in) }',
    ].join('\n'),
    [`${goLibrary}/options.go`]: 'package demo\n\nfunc Parse(request *extractor.Request) { _ = request.DecodeInputs(&in) }\n',
  }
  const go = stageFindings(repository(goFiles), goLibrary)
  assert.deepEqual(go.factories, ['StageColumns has no exported factory: add a public function that returns the stage (decision 0019)'])
  assert.deepEqual(
    go.options.map(problem => problem.split(' reads')[0]),
    [`${goLibrary}/stages.go:10`],
  )

  const csharpLibrary = 'packages/extractors/sdk-dotnet/Demo'
  const csharpFiles = {
    [`${csharpLibrary}/Demo.csproj`]: '<Project Sdk="Microsoft.NET.Sdk" />',
    [`${csharpLibrary}/Demo.cs`]: [
      'public static class Demo',
      '{',
      '    public const string StageTables = "tables";',
      '    public const string StageColumns = "columns";',
      '    public const string StageKeys = "keys";',
      '    public static Stage<DemoContext> Tables { get; } = new(StageTables, context => { });',
      '    public static Stage<DemoContext> Columns(string prefix) { return new(StageColumns, context => context.Keep(prefix)); }',
      '    public static Stage<DemoContext> Keys => new("StageKeys", context => { });',
      '    public static string Prefix(Request request) => request.Inputs["prefix"]?.ToString();',
      '}',
    ].join('\n'),
    [`${csharpLibrary}/DemoOptions.cs`]: 'public static class DemoOptions { public static string Of(Request r) => r.Inputs["x"]; }',
  }
  const csharp = stageFindings(repository(csharpFiles), csharpLibrary)
  assert.deepEqual(csharp.factories, ['StageKeys has no exported factory: add a public function that returns the stage (decision 0019)'])
  assert.deepEqual(
    csharp.options.map(problem => problem.split(' reads')[0]),
    [`${csharpLibrary}/Demo.cs:9`],
  )
})

test('the pending lists are a ratchet: a new violation fails, and a listed library that follows a rule must leave', () => {
  const lib = `${crate}/src/lib.rs`
  const violating = repository({
    ...rustFiles,
    [lib]: rustFiles[lib].replace('    run(defaults(&options))', '    let _ = &cx.definition()["inputs"];\n    run(defaults(&options))'),
  })
  // Unlisted, the violation fails; listed, it passes.
  assert.equal(stagesProblems(violating, declared, pendingNone).length, 1)
  assert.deepEqual(stagesProblems(violating, declared, {factories: [], options: [crate]}), [])
  // Listed but following the rule: remove it.
  assert.deepEqual(stagesProblems(repository(rustFiles), declared, {factories: [crate], options: []}), [
    `${stagesFile}: ${crate} now follows (e) a factory per stage; remove it from factories, which only shrinks`,
  ])
  // Added since the base revision, listed twice, or not a built-in's library.
  const added = stagesProblems(violating, declared, {factories: [], options: [crate]}, pendingNone)
  assert.deepEqual(added, [
    `${stagesFile}: ${crate} was added to options; the list only shrinks, so new code follows .decisions/0019-extractors-are-stage-pipelines.md`,
  ])
  const stale = stagesProblems(violating, declared, {factories: ['packages/extractors/gone'], options: [crate, crate]})
  assert.ok(
    stale.includes(`${stagesFile}: packages/extractors/gone is not an extractor built-in's library; remove it from factories`),
    stale.join('\n'),
  )
  assert.ok(stale.includes(`${stagesFile}: ${crate} is listed twice under options`), stale.join('\n'))
  assert.deepEqual(stagesProblems(violating, declared, {factories: []}), [
    `${stagesFile}: expected options, a list of libraries`,
    `${crate}: ${stageFindings(violating, crate).options[0]}`,
  ])
  // A renderer's library isn't read: only extractors compose stages.
  assert.deepEqual(stagesProblems(violating, {'renderers/tables': {library: [crate]}}, pendingNone), [])
})

test('check applies the stage rules when given the pending lists, and its base', () => {
  const lib = `${crate}/src/lib.rs`
  const files = {
    ...rustFiles,
    [lib]: rustFiles[lib].replace('    run(defaults(&options))', '    let _ = &cx.definition()["inputs"];\n    run(defaults(&options))'),
  }
  const run = options =>
    check({
      builtIns: ['extractors/tables'],
      registry: {parts: declared, pending: []},
      repo: repository(files),
      context: {},
      ...options,
    }).filter(problem => problem.includes('decision 0019') || problem.includes(stagesFile))
  assert.deepEqual(run({}), [])
  assert.equal(run({stages: pendingNone}).length, 1)
  assert.deepEqual(run({stages: {factories: [], options: [crate]}, baseStages: {factories: [], options: [crate]}}), [])
})
