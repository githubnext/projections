// What a revision locks, for the OSV scan (osv-scan.mjs): the packages in the root package-lock.json (npm) and
// Cargo.lock (crates.io), and in every tracked NuGet packages.lock.json, Go go.mod, Python requirements*.txt (exact pins
// only: a range names no one version), uv.lock and poetry.lock, and in the crates vendored under packages/vendor. Files
// under fixtures/ and testdata/ are test data and aren't read. A pull request's check compares two revisions file by
// file: what each lockfile adds, or moves to another version.

/**
 * Registry packages in an npm v2/v3 lockfile, each at its install path (`at`); workspace links and the root aren't
 * published packages.
 */
export function npmPackages(lock) {
  const found = []
  for (const [key, entry] of Object.entries(lock.packages ?? {})) {
    if (!key.includes('node_modules/') || entry.link || !entry.version) continue
    const name = entry.name ?? key.slice(key.lastIndexOf('node_modules/') + 'node_modules/'.length)
    found.push({ecosystem: 'npm', name, version: entry.version, at: key})
  }
  return found
}

/** crates.io packages in a Cargo.lock; path and git dependencies have no registry source. */
export function cratePackages(text) {
  const found = []
  for (const block of text.split(/^\[\[package\]\]$/mu).slice(1)) {
    const field = name => new RegExp(`^${name} = "([^"]*)"$`, 'm').exec(block)?.[1]
    if (field('source')?.startsWith('registry+')) found.push({ecosystem: 'crates.io', name: field('name'), version: field('version')})
  }
  return found
}

/**
 * A crate vendored under packages/vendor, as the crates.io package it was copied from: its manifest's `[package]` name
 * and version. Cargo.lock records a vendored crate as a path dependency, with no registry source, so cratePackages
 * leaves it out.
 */
export function vendoredCrate(text) {
  const table = /^\[package\]$(?<body>[\s\S]*?)(?=^\[|(?![\s\S]))/mu.exec(text)?.groups?.body ?? ''
  const field = name => new RegExp(`^${name} = "([^"]*)"$`, 'm').exec(table)?.[1]
  const [name, version] = [field('name'), field('version')]
  return name && version ? [{ecosystem: 'crates.io', name, version}] : []
}

/**
 * NuGet packages in a packages.lock.json, for every target framework (`at`); project references aren't published
 * packages.
 */
export function nugetPackages(lock) {
  const found = []
  for (const [at, framework] of Object.entries(lock.dependencies ?? {})) {
    for (const [name, entry] of Object.entries(framework)) {
      if (entry.type !== 'Project' && entry.resolved) found.push({ecosystem: 'NuGet', name, version: entry.resolved, at})
    }
  }
  return found
}

/** The lines of a go.mod directive, single or in a block, split into words, without comments. */
function goDirective(text, verb) {
  const lines = []
  let block = false
  for (const raw of text.split('\n')) {
    const words = raw
      .replace(/\/\/.*$/u, '')
      .trim()
      .split(/\s+/u)
      .filter(Boolean)
    if (block) {
      if (words.length === 1 && words[0] === ')') block = false
      else if (words.length) lines.push(words)
    } else if (words[0] === verb) {
      if (words.length === 2 && words[1] === '(') block = true
      else lines.push(words.slice(1))
    }
  }
  return lines
}

/**
 * Go modules a go.mod requires, which since Go 1.17 lists every module the build uses, after its replace directives: a
 * module replaced by a local directory isn't fetched. go.sum isn't read: it also holds modules only consulted for the
 * module graph, and older versions, which the build doesn't use.
 */
export function goPackages(text) {
  const replaced = new Map()
  for (const words of goDirective(text, 'replace')) {
    const arrow = words.indexOf('=>')
    const [from, fromVersion] = words.slice(0, arrow)
    const [to, toVersion] = words.slice(arrow + 1)
    replaced.set(fromVersion ? `${from}@${fromVersion}` : from, toVersion ? {name: to, version: toVersion} : undefined)
  }
  const found = []
  for (const [name, version] of goDirective(text, 'require')) {
    const key = replaced.has(`${name}@${version}`) ? `${name}@${version}` : name
    const target = replaced.has(key) ? replaced.get(key) : {name, version}
    if (target) found.push({ecosystem: 'Go', ...target})
  }
  return found
}

/** PyPI packages a requirements file pins exactly (`name==version`); a range names no one version to check. */
export function requirementsPackages(text) {
  const found = []
  // A backslash continues a line, as pip-compile writes each pin's --hash options.
  for (const raw of text.replaceAll(/\\\r?\n/gu, ' ').split('\n')) {
    const line = raw
      .replace(/(^|\s)#.*$/u, '')
      .replaceAll(/\s--hash[=\s]\S+/gu, '')
      .trim()
    const pin = /^([A-Za-z0-9][\w.-]*)(?:\[[^\]]*\])?\s*===?\s*([^\s,;]+)\s*(?:;.*)?$/u.exec(line)
    if (pin) found.push({ecosystem: 'PyPI', name: pin[1], version: pin[2]})
  }
  return found
}

/** PyPI packages in a uv.lock or poetry.lock; workspace members and path, Git and URL sources aren't from PyPI. */
export function pythonLockPackages(text) {
  const found = []
  for (const section of text.split(/^\[\[package\]\]$/mu).slice(1)) {
    const block = section.split(/^\[(?!package\.)/mu)[0]
    const field = name => new RegExp(`^${name} = "([^"]*)"$`, 'm').exec(block)?.[1]
    const uvSource = /^source = \{ ?(\w+)/mu.exec(block)?.[1]
    const fromIndex = uvSource ? uvSource === 'registry' : !/^\[package\.source\]$/mu.test(block)
    if (fromIndex && field('name') && field('version')) found.push({ecosystem: 'PyPI', name: field('name'), version: field('version')})
  }
  return found
}

/** The tracked dependency files beyond the root lockfiles, each with its reader; test data isn't scanned. */
export const readers = [
  {match: /(?:^|\/)packages\.lock\.json$/u, read: text => nugetPackages(JSON.parse(text))},
  {match: /(?:^|\/)go\.mod$/u, read: goPackages},
  {match: /(?:^|\/)requirements[^/]*\.txt$/u, read: requirementsPackages},
  {match: /(?:^|\/)(?:uv|poetry)\.lock$/u, read: pythonLockPackages},
  {match: /^packages\/vendor\/[^/]+\/Cargo\.toml$/u, read: vendoredCrate},
]
const testData = /(?:^|\/)(?:fixtures|testdata)\//u
/** The root lockfiles, always read: npm's and Cargo's. */
const rootLockfiles = [
  {path: 'package-lock.json', read: text => npmPackages(JSON.parse(text))},
  {path: 'Cargo.lock', read: cratePackages},
]

/** Which of these repository paths are scanned, each with its reader. */
export function scanned(paths) {
  return paths.flatMap(path => {
    const reader = testData.test(path) ? undefined : readers.find(({match}) => match.test(path))
    return reader ? [{path, read: reader.read}] : []
  })
}

/** How an ecosystem compares package names: PyPI's normalized form (PEP 503) and NuGet's case-insensitive one. */
const nameForms = {
  PyPI: name => name.toLowerCase().replaceAll(/[-_.]+/gu, '-'),
  NuGet: name => name.toLowerCase(),
}
const sameName = name => name

/** A package's identity across ecosystems and versions, its name in the form its ecosystem compares. */
const packageKey = ({ecosystem, name, version}) => `${ecosystem} ${(nameForms[ecosystem] ?? sameName)(name)}@${version}`

/**
 * Each package a revision locks, with the file that locks it: its root lockfiles and every scanned file among `paths`,
 * read by `read` (which gives undefined for a file the revision lacks).
 */
export function lockedPackages(paths, read) {
  return [...rootLockfiles, ...scanned(paths)].flatMap(({path, read: parse}) => {
    const text = read(path)
    return text === undefined ? [] : parse(text).map(item => ({file: path, ...item}))
  })
}

/** The packages, once each, without where they're locked: what OSV is asked about. */
export function distinctPackages(entries) {
  return [...new Map(entries.map(({file, at, ...item}) => [packageKey(item), item])).values()]
}

/**
 * The packages `after` locks that the same place in `before` didn't: each dependency a lockfile adds, and each it moves
 * to another version, even one locked elsewhere already. A place is a lockfile and, where one file locks a package more
 * than once, where in it (`at`: npm's install path, NuGet's target framework). A renamed or new lockfile adds all of its
 * packages.
 */
export function changedPackages(before, after) {
  const placeKey = entry => `${entry.file} ${entry.at ?? ''} ${packageKey(entry)}`
  const known = new Set(before.map(placeKey))
  return distinctPackages(after.filter(entry => !known.has(placeKey(entry))))
}
