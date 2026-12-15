// Code breakdown, part of extract.mjs: what a file is (product, test or other), its language, and which of its lines
// count. Pure functions of a path and a text, so the tests can hold each rule to a small example.
import {
  ASSET_ROOTS,
  BENCHMARK_DIRECTORIES,
  BROWSER_TEST_DIRECTORY,
  CONFIG_FILES,
  CONFIG_PATTERNS,
  DOCS_ROOTS,
  EXAMPLE_ROOTS,
  FIXTURE_DIRECTORIES,
  GENERATED_DIRECTORIES,
  GENERATED_HEADER_LINES,
  GENERATED_MARKERS,
  GENERATED_NAMES,
  LANGUAGES,
  LOCKFILES,
  PROSE_NAMES,
  PACKAGE_TOOLING_DIRECTORIES,
  STORY_ROOTS,
  TEST_DIRECTORIES,
  TOOLING_PATTERNS,
  TOOLING_ROOTS,
  UNKNOWN_LANGUAGE,
  VENDOR_DIRECTORIES,
} from './constants.mjs'

/** A file name's extension, lowercase and without its dot; `''` for none. */
export function extensionOf(file) {
  const name = file.slice(file.lastIndexOf('/') + 1)
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ''
}

/** A file's Linguist language, by its extension. */
export function languageOf(file) {
  const name = file.slice(file.lastIndexOf('/') + 1)
  if (PROSE_NAMES.test(name)) return 'Text'
  return LANGUAGES[extensionOf(file)] ?? UNKNOWN_LANGUAGE
}

const TEST_FILE = [
  /\.(test|spec)\.[^.]+$/u,
  /_test\.go$/u,
  /^test_.+\.py$/u,
  /_test\.py$/u,
  /Tests?\.(cs|java|kt|swift)$/u,
  /^tests?\.rs$/u,
  /_tests?\.rs$/u,
]
const STORY = /\.stories\.[^.]+$/u
const BENCHMARK_FILE = /\.bench\.[^.]+$/u
const PROSE_EXTENSIONS = new Set(['md', 'mdx', 'txt'])

/**
 * What a file is by its path alone: `{category, kind}`, `category` one of product, test or other and `kind` what an
 * other file is (`fixtures`, `docs`, …). `area` is the area's directory (`''` for the project's root), so a package's
 * own `scripts/` and `browser/` directories are told from directories of the same name deeper in its source.
 */
export function classifyPath(file, area = '') {
  const parts = file.split('/')
  const name = parts.at(-1)
  const directories = parts.slice(0, -1)
  const top = directories[0]
  const inArea = area && file.startsWith(`${area}/`) ? file.slice(area.length + 1).split('/') : parts
  const ownDirectory = inArea.length > 1 ? inArea[0] : undefined
  const extension = extensionOf(file)

  if (LOCKFILES.has(name) || GENERATED_NAMES.test(name) || GENERATED_DIRECTORIES.some(directory => file.startsWith(directory))) {
    return other('generated')
  }
  if (top && EXAMPLE_ROOTS.has(top)) return other('examples')
  if (top && TOOLING_ROOTS.has(top) && !STORY_ROOTS.some(root => file.startsWith(root))) return other('tooling')
  if (directories.some(directory => FIXTURE_DIRECTORIES.has(directory)) || name === 'scenarios.json') return other('fixtures')
  if (directories.some(directory => VENDOR_DIRECTORIES.has(directory))) return other('vendored')
  if ((top && DOCS_ROOTS.has(top)) || PROSE_EXTENSIONS.has(extension) || PROSE_NAMES.test(name)) return other('docs')
  if (STORY.test(name) || STORY_ROOTS.some(root => file.startsWith(root))) return other('stories')
  if (directories.some(directory => BENCHMARK_DIRECTORIES.has(directory)) || BENCHMARK_FILE.test(name)) return other('benchmarks')
  if (
    directories.some(directory => TEST_DIRECTORIES.has(directory)) ||
    ownDirectory === BROWSER_TEST_DIRECTORY ||
    TEST_FILE.some(pattern => pattern.test(name))
  ) {
    return {category: 'test'}
  }
  if (PACKAGE_TOOLING_DIRECTORIES.has(ownDirectory) || TOOLING_PATTERNS.some(pattern => pattern.test(name))) return other('tooling')
  if (CONFIG_FILES.has(name) || CONFIG_PATTERNS.some(pattern => pattern.test(name))) return other('config')
  if (parts.some(part => part.startsWith('.'))) return other('tooling')
  if (extension === 'svg' || (top && ASSET_ROOTS.has(top))) return other('assets')
  return {category: 'product'}
}

function other(kind) {
  return {category: 'other', kind}
}

/** Whether a text says, in its first lines, that a tool generated it. */
export function isGenerated(text) {
  let end = 0
  for (let line = 0; line < GENERATED_HEADER_LINES && end !== -1; line += 1) end = text.indexOf('\n', end + 1)
  return GENERATED_MARKERS.test(end === -1 ? text : text.slice(0, end))
}

/** A glob as a regular expression: `**` any characters (`**\/` any directories), `*` any but `/`, `?` one but `/`. */
export function globPattern(glob) {
  let source = ''
  for (let index = 0; index < glob.length; index += 1) {
    const character = glob[index]
    if (character === '*' && glob[index + 1] === '*') {
      const slash = glob[index + 2] === '/'
      source += slash ? '(?:.*/)?' : '.*'
      index += slash ? 2 : 1
    } else if (character === '*') source += '[^/]*'
    else if (character === '?') source += '[^/]'
    else source += character.replaceAll(/[.+^${}()|[\]\\]/gu, '\\$&')
  }
  return new RegExp(`^${source}$`, 'u')
}
