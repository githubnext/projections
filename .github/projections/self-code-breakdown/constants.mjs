// Code breakdown, part of extract.mjs: the classification rules as data. Each rule's `rule` text is what the
// extraction's metadata records, so a reader of the view sees exactly how a line was counted.

/** The largest file read, in bytes: anything bigger is data, not code someone writes, and is skipped. */
export const MAX_FILE_BYTES = 2 * 1024 * 1024

/** How many of a file's first lines may say it is generated. */
export const GENERATED_HEADER_LINES = 5

/** Directories of build output and installed dependencies: their files are skipped where a checkout lists them. */
export const BUILD_DIRECTORIES = new Set(['dist', 'target', 'node_modules'])

/** Extensions of files that hold no lines to count. */
export const BINARY_EXTENSIONS = new Set([
  'png',
  'jpg',
  'jpeg',
  'gif',
  'ico',
  'webp',
  'woff',
  'woff2',
  'ttf',
  'otf',
  'wasm',
  'zip',
  'gz',
  'tgz',
  'pdf',
  'mp4',
  'webm',
])

/** Linguist names by extension (lowercase, without the dot), for the languages this project holds. */
export const LANGUAGES = {
  rs: 'Rust',
  ts: 'TypeScript',
  mts: 'TypeScript',
  cts: 'TypeScript',
  tsx: 'TSX',
  js: 'JavaScript',
  mjs: 'JavaScript',
  cjs: 'JavaScript',
  jsx: 'JavaScript',
  go: 'Go',
  py: 'Python',
  java: 'Java',
  kt: 'Kotlin',
  gradle: 'Gradle',
  cs: 'C#',
  csproj: 'XML',
  props: 'XML',
  xml: 'XML',
  swift: 'Swift',
  rb: 'Ruby',
  ex: 'Elixir',
  exs: 'Elixir',
  tf: 'HCL',
  prisma: 'Prisma',
  sql: 'SQL',
  css: 'CSS',
  html: 'HTML',
  svg: 'SVG',
  json: 'JSON',
  yaml: 'YAML',
  yml: 'YAML',
  toml: 'TOML',
  md: 'Markdown',
  mdx: 'Markdown',
  txt: 'Text',
  csv: 'CSV',
  sh: 'Shell',
}
/** The language of a file whose extension isn't above. */
export const UNKNOWN_LANGUAGE = 'Other'

/** Languages whose comments are `//` and `/* … *\/`. */
export const SLASH_COMMENTS = new Set([
  'Rust',
  'TypeScript',
  'TSX',
  'JavaScript',
  'Go',
  'Java',
  'Kotlin',
  'Gradle',
  'C#',
  'Swift',
  'Prisma',
])
/** Languages whose comments are `/* … *\/` only. */
export const BLOCK_COMMENTS = new Set(['CSS'])
/** Languages whose comments start with `#`. */
export const HASH_COMMENTS = new Set(['Python', 'Ruby', 'Elixir', 'HCL', 'Shell', 'YAML', 'TOML'])

/** The three categories, in the order a view stacks them. */
export const CATEGORIES = ['product', 'test', 'other']

/** What an `other` line is, in the order a view lists them. */
export const OTHER_KINDS = ['fixtures', 'generated', 'vendored', 'docs', 'config', 'tooling', 'examples', 'stories', 'benchmarks', 'assets']

/** What a product line's verification is, strongest first. */
export const VERIFICATION_LEVELS = ['proved', 'mutationChecked', 'propertyTested', 'unverified']

/** Directory names that hold test data rather than tests or product: fixtures, golden outputs and snapshots. */
export const FIXTURE_DIRECTORIES = new Set([
  'fixtures',
  '__fixtures__',
  'testdata',
  'golden',
  'goldens',
  'snapshots',
  '__snapshots__',
  'conformance',
])
/** Directory names of third-party code and data copied in. */
export const VENDOR_DIRECTORIES = new Set(['vendor', 'third_party'])
/** Directory names that hold tests. */
export const TEST_DIRECTORIES = new Set(['tests', 'test', '__tests__', 'e2e'])
/** A package's own directory of browser tests (Playwright), directly in its root. */
export const BROWSER_TEST_DIRECTORY = 'browser'
/** Directory names that hold benchmarks. */
export const BENCHMARK_DIRECTORIES = new Set(['benches', 'bench', 'benchmarks'])
/** A package's own directories of build, maintenance and verification scripts (Verus's specification mutants). */
export const PACKAGE_TOOLING_DIRECTORIES = new Set(['scripts', 'mutants'])

/** File names that are dependency lockfiles. */
export const LOCKFILES = new Set([
  'package-lock.json',
  'Cargo.lock',
  'go.sum',
  'yarn.lock',
  'pnpm-lock.yaml',
  'Package.resolved',
  'packages.lock.json',
  'mix.lock',
  'Gemfile.lock',
  'poetry.lock',
  'uv.lock',
])

/** File names that configure a package, its build or its editor rather than being its code. */
export const CONFIG_FILES = new Set([
  'package.json',
  'Cargo.toml',
  'go.mod',
  'pyproject.toml',
  'setup.cfg',
  'Gemfile',
  'mix.exs',
  'Package.swift',
  'build.gradle',
  'settings.gradle',
  'gradle.properties',
  'nuget.config',
  'Directory.Build.props',
  'rust-toolchain.toml',
  'rustfmt.toml',
  'clippy.toml',
  'dist-workspace.toml',
  'verus.toml',
  '.gitignore',
  '.gitattributes',
  '.npmrc',
  '.node-version',
  '.editorconfig',
  '.oxfmtrc.json',
  '.vscodeignore',
])
/** File name patterns that configure a package: TypeScript projects and .NET projects. */
export const CONFIG_PATTERNS = [/^tsconfig(\..+)?\.json$/u, /\.csproj$/u]
/** File name patterns of tooling: build and test runner configuration, and lint baselines. */
export const TOOLING_PATTERNS = [/\.config\.[cm]?[jt]s$/u, /^eslint[-.]/u, /^build\.rs$/u]

/** Top-level directories whose files are documentation. */
export const DOCS_ROOTS = new Set(['docs', 'changelog.d', 'notices'])
/** Top-level directories whose files are this repository's own tooling: CI, scripts and its self-projections. */
export const TOOLING_ROOTS = new Set(['tools', '.github', '.cargo', '.agents', '.built-ins', '.vscode', '.devcontainer'])
/** Top-level directories of examples. */
export const EXAMPLE_ROOTS = new Set(['examples'])
/** Top-level directories of design assets. */
export const ASSET_ROOTS = new Set(['brand'])
/** Where Storybook stories live, beside `*.stories.*` files anywhere. */
export const STORY_ROOTS = ['tools/storybook/']
/** Prose file names without an extension. */
export const PROSE_NAMES = /^(LICEN[CS]E|NOTICE|AUTHORS|CODEOWNERS|COPYING)(\..*)?$/u

/** What a comment among a file's first lines says when it is generated. */
export const GENERATED_MARKERS =
  /^\s*(?:\/\/[!/]?|#|\/?\*+|<!--|--)\s*(?:@generated\b|DO NOT EDIT\b|(?:This file (?:is|was) )?(?:[Aa]uto-?)?[Gg]enerated (?:by|from)\b)/mu
/** File names a generator writes. */
export const GENERATED_NAMES = /\.generated\.[^.]+$/u
/**
 * Directories a generator writes without a marker (JSON has no comments): the published JSON Schemas and the internal
 * ones, which packages/schemas/scripts/generate.mjs writes from the TypeBox sources in packages/schemas/src.
 */
export const GENERATED_DIRECTORIES = ['packages/schemas/schemas/', 'packages/schemas/internal/']

/**
 * The view's sections, by an area path's leading directory (the first match wins): what the area is part of. An area
 * under none of them is in `DEFAULT_GROUP`.
 */
export const GROUPS = [
  {prefix: 'packages/extractors/', title: 'Extractors'},
  {prefix: 'packages/renderers/', title: 'Renderers'},
  {prefix: 'packages/comparators/', title: 'Comparators'},
  {prefix: 'packages/host/', title: 'Hosts and integrations'},
  {prefix: 'packages/integrations/', title: 'Hosts and integrations'},
  {prefix: 'packages/', title: 'Core'},
  {prefix: 'tools/', title: 'Tooling'},
  {prefix: 'examples/', title: 'Examples'},
]
export const DEFAULT_GROUP = 'Repository'
/** The label of the area holding the project's root files. */
export const ROOT_AREA = '.'

/** The mutation-testing configurations: each examines globs of product files whose tests kill every viable mutant. */
export const MUTANTS_CONFIGS = ['.cargo/mutants.toml', '.cargo/mutants-cli.toml']

/** A Rust crate whose directory holds this file is checked by Verus. */
export const VERUS_CONFIG = 'verus.toml'

/** The rules this extraction records in its metadata, in the order they apply. */
export const RULES = [
  {
    id: 'skipped',
    applies: 'every file',
    rule: 'Binary files (images, fonts, WebAssembly, archives), files over 2 MiB and build output (`dist/`, `target/`, `node_modules/`, should a checkout list any) are not counted.',
  },
  {
    id: 'lines',
    applies: 'every counted file',
    rule: 'A line counts when it is not blank once comments are removed (`//` and `/* */` in C-like languages, `#` in Python, Ruby, Elixir, HCL, shell, YAML and TOML); prose and data count their non-blank lines.',
  },
  {
    id: 'generated',
    applies: 'other',
    rule: 'Lockfiles, `*.generated.*` files, files a comment in whose first 5 lines says `@generated`, `DO NOT EDIT` or `Generated by`/`from`, and the JSON Schemas packages/schemas/scripts/generate.mjs writes (`packages/schemas/schemas/`, `packages/schemas/internal/`) are other (generated).',
  },
  {
    id: 'fixtures',
    applies: 'other',
    rule: 'Files under a `fixtures`, `testdata`, `golden`, `snapshots` or `conformance` directory, and renderer `scenarios.json`, are other (fixtures): test data in any language, not tests.',
  },
  {
    id: 'vendored',
    applies: 'other',
    rule: 'Files under a `vendor` or `third_party` directory are other (vendored): third-party code and data copied in.',
  },
  {
    id: 'docs',
    applies: 'other',
    rule: 'Markdown, text, licences and everything under `docs/`, `changelog.d/` and `notices/` are other (docs).',
  },
  {id: 'examples', applies: 'other', rule: 'Everything under `examples/` is other (examples).'},
  {id: 'stories', applies: 'other', rule: 'Storybook stories (`*.stories.*`) and `tools/storybook/` are other (stories).'},
  {id: 'benchmarks', applies: 'other', rule: 'Files under `benches/`, `bench/` or `benchmarks/`, and `*.bench.*`, are other (benchmarks).'},
  {
    id: 'test',
    applies: 'test',
    rule: 'Files under a `tests`, `test`, `__tests__` or `e2e` directory or a package root `browser/` directory, `*.test.*`, `*.spec.*`, `*_test.go`, `test_*.py`, Rust `tests.rs` modules, and the lines of a Rust `#[cfg(test)] mod … { }` block inside a product file, are test.',
  },
  {
    id: 'tooling',
    applies: 'other',
    rule: 'Everything under `tools/`, `.github/`, `.cargo/` and `.built-ins/`, a package `scripts/` or `mutants/` directory (the Verus specification mutants), `build.rs`, `*.config.*` and `eslint*` files, and other dotfiles (linter and check configuration) are other (tooling).',
  },
  {
    id: 'config',
    applies: 'other',
    rule: 'Package manifests, toolchain and editor configuration (`package.json`, `Cargo.toml`, `tsconfig*.json`, `.gitignore`, …) are other (config).',
  },
  {id: 'assets', applies: 'other', rule: 'SVG and everything under `brand/` are other (assets).'},
  {id: 'product', applies: 'product', rule: 'Every other counted line is product.'},
  {
    id: 'proved',
    applies: 'product',
    rule: 'A product line is proved when it is inside a `verus! { }` block of a Rust crate that has a `verus.toml` (packages/engine/VERIFICATION.md): Verus proves that code meets its specification for every input. Nothing else is called proved.',
  },
  {
    id: 'mutation-checked',
    applies: 'product',
    rule: 'A product line not proved is mutation-checked when its file matches `examine_globs` (and not `exclude_globs`) of `.cargo/mutants.toml` or `.cargo/mutants-cli.toml`: its tests kill every viable mutant (packages/engine/TESTING.md). Evidence, not proof.',
  },
  {
    id: 'property-tested',
    applies: 'product',
    rule: 'A remaining product line is property-tested when its Rust file, or a `tests.rs` or `tests/` module beside it in `src/`, uses proptest. Evidence, not proof. Property suites in a crate `tests/` directory are listed per area, not attributed to lines.',
  },
  {id: 'unverified', applies: 'product', rule: 'Every other product line is unverified: example-based tests may still cover it.'},
]
