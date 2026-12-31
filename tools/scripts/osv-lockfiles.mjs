// What a revision locks, for the OSV scan (osv-scan.mjs): the packages in the root package-lock.json (npm) and
// Cargo.lock (crates.io), and in every tracked NuGet packages.lock.json, Go go.mod, Python requirements*.txt (exact pins
// only: a range names no one version), uv.lock and poetry.lock, and in the crates vendored under packages/vendor. Files
// under fixtures/ and testdata/ are test data and aren't read. A pull request's check compares two revisions file by
// file: what each lockfile adds, or moves to another version.

/** Where Node finds `name` from the package at lockfile path `from`: its own node_modules, then each parent's. */
function resolveFrom(packages, from, name) {
  for (let base = from; ; base = base.slice(0, Math.max(base.lastIndexOf('/node_modules/'), 0))) {
    const candidate = base ? `${base}/node_modules/${name}` : `node_modules/${name}`
    if (packages[candidate]) return candidate
    if (!base) return undefined
  }
}

/** Whether a lockfile entry is a published package, not the root, a workspace or a link to one. */
const isRegistryPackage = (key, entry) => key.includes('node_modules/') && !entry.link && Boolean(entry.version)

/** A lockfile entry's package name: its own, or the last node_modules segment of its path. */
const entryName = (key, entry) => entry.name ?? key.slice(key.lastIndexOf('node_modules/') + 'node_modules/'.length)

/**
 * Registry packages in an npm v2/v3 lockfile. Each is listed as locked (`at: 'locked'`) and once for each package that
 * depends on it (`at`: that package's name, or a workspace's path), so a dependency moved to a version
 * locked elsewhere is a change while one npm merely hoists or nests elsewhere isn't. Workspace links and the root aren't
 * published packages.
 */
export function npmPackages(lock) {
  const packages = lock.packages ?? {}
  const found = []
  for (const [key, entry] of Object.entries(packages)) {
    const registry = isRegistryPackage(key, entry)
    const dependant = registry ? {by: entryName(key, entry), byVersion: entry.version} : {by: key || '.', byVersion: ''}
    if (registry) found.push({ecosystem: 'npm', name: entryName(key, entry), version: entry.version})
    const wanted = {...entry.dependencies, ...entry.devDependencies, ...entry.optionalDependencies, ...entry.peerDependencies}
    for (const name of Object.keys(wanted)) {
      const target = resolveFrom(packages, key, name)
      if (target !== undefined && isRegistryPackage(target, packages[target])) {
        const version = packages[target].version
        found.push({ecosystem: 'npm', name: entryName(target, packages[target]), version, ...dependant, as: name})
      }
    }
  }
  return found
}

/**
 * A Cargo.lock's packages: each `[[package]]`'s name, version, source and `dependencies` (`name`, `name version` or
 * `name version (source)`).
 */
function cargoBlocks(text) {
  return text
    .split(/^\[\[package\]\]$/mu)
    .slice(1)
    .map(block => {
      const field = name => new RegExp(`^${name} = "([^"]*)"$`, 'm').exec(block)?.[1]
      const list = /^dependencies = \[(?<items>[^\]]*)\]/mu.exec(block)?.groups?.items ?? ''
      const dependencies = [...list.matchAll(/"(?<name>[^" ]+)(?: (?<version>[^" ]+))?(?: \((?<source>[^"]+)\))?"/gu)].map(
        ({groups}) => groups,
      )
      const source = field('source')
      return {name: field('name'), version: field('version'), source, registry: Boolean(source?.startsWith('registry+')), dependencies}
    })
}

/** Whether a field a dependency may leave out matches: left out, or the same. */
const unnamedOr = (wanted, actual) => wanted === undefined || wanted === actual

/**
 * crates.io packages in a Cargo.lock: each locked one, and each dependency of each package, workspace crates included
 * (`by` the dependant's name, `byVersion` its version). Path and git dependencies have no registry source.
 */
export function cratePackages(text) {
  const blocks = cargoBlocks(text)
  const found = blocks.filter(({registry}) => registry).map(({name, version}) => ({ecosystem: 'crates.io', name, version}))
  for (const dependant of blocks) {
    for (const {name, version, source} of dependant.dependencies) {
      // Cargo.lock names a dependency's version only when it locks more than one, and its source only when one version
      // comes from more than one.
      const target = blocks.find(block => block.name === name && unnamedOr(version, block.version) && unnamedOr(source, block.source))
      if (target?.registry) {
        found.push({ecosystem: 'crates.io', name, version: target.version, by: dependant.name, byVersion: dependant.version, as: name})
      }
    }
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

/** An environment marker as compared: whitespace outside its quoted values dropped, every value in single quotes. */
export function canonicalMarker(marker) {
  return marker
    .split(/('[^']*'|"[^"]*")/u)
    .map((part, index) => (index % 2 === 1 ? `'${part.slice(1, -1)}'` : part.replaceAll(/\s+/gu, '')))
    .join('')
}

/**
 * PyPI packages a requirements file pins exactly (`name==version`), each under its environment marker (`at`); a range
 * names no one version to check.
 */
export function requirementsPackages(text) {
  const found = []
  // A backslash continues a line, as pip-compile writes each pin's --hash options.
  for (const raw of text.replaceAll(/\\\r?\n/gu, ' ').split('\n')) {
    const line = raw
      .replace(/(^|\s)#.*$/u, '')
      .replaceAll(/\s--hash[=\s]\S+/gu, '')
      .trim()
    const pin = /^([A-Za-z0-9][\w.-]*)(?:\[[^\]]*\])?\s*===?\s*([^\s,;]+)\s*(?:;(.*))?$/u.exec(line)
    // A pin under an environment marker is its own place (`at`), as a NuGet target framework is.
    const marker = pin?.[3]?.trim() ? canonicalMarker(pin[3]) : undefined
    if (pin) found.push({ecosystem: 'PyPI', name: pin[1], version: pin[2], ...(marker ? {at: marker} : {})})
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
    // uv locks a version per environment when they differ: its `resolution-markers` are its place (`at`).
    const markers = /^resolution-markers = \[(?<items>[^\]]*)\]/mu.exec(block)?.groups?.items ?? ''
    const at = [...markers.matchAll(/"([^"]*)"/gu)]
      .map(([, marker]) => canonicalMarker(marker))
      .toSorted()
      .join(' || ')
    if (fromIndex && field('name') && field('version')) {
      found.push({ecosystem: 'PyPI', name: field('name'), version: field('version'), ...(at ? {at} : {})})
    }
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
  return [...new Map(entries.map(({file, at, by, byVersion, as, ...item}) => [packageKey(item), item])).values()]
}

/**
 * The dependencies of one dependant and name a lockfile moves, given the (dependant version, package) pairs `before`
 * had: a pair that's new for a dependant version locked before is a move; one for a new dependant version (an upgrade)
 * is new only if no version of it had that package. Copies don't count: npm can duplicate or hoist a dependant without
 * changing what it uses, so a copy that moves to what another copy of the same version already uses isn't new.
 */
function movedInSlot(before, after) {
  const pairs = new Set(before.map(pair => `${pair.byVersion} ${pair.key}`))
  const versions = new Set(before.map(pair => pair.byVersion))
  const packages = new Set(before.map(pair => pair.key))
  return after.filter(entry => {
    if (pairs.has(`${entry.byVersion} ${packageKey(entry)}`)) return false
    return versions.has(entry.byVersion) || !packages.has(packageKey(entry))
  })
}

/** Where a locked package is: its lockfile and, for NuGet, its target framework. */
const lockedKey = entry => `${entry.file} ${entry.at ?? ''} ${packageKey(entry)}`

/** A dependency's slot: its lockfile, its dependant and the name it asks for. */
const slotKey = entry => `${entry.file} ${entry.by} ${entry.as}`

/**
 * The packages `after` locks that `before` didn't, in the same place: each dependency a lockfile adds, and each it moves
 * to another version, even one locked elsewhere already. A place is a lockfile, a NuGet target framework (`at`), and
 * for npm and Cargo, the package that depends on it and the name it asks for (movedInSlot). So the versions an upgraded
 * package keeps aren't new, nor is a package npm only hoists or nests elsewhere. A renamed or new lockfile adds all of
 * its packages.
 */
export function changedPackages(before, after) {
  const isEdge = entry => entry.by !== undefined
  const locked = new Set(before.filter(entry => !isEdge(entry)).map(lockedKey))
  const slots = new Map()
  const slot = entry => {
    if (!slots.has(slotKey(entry))) slots.set(slotKey(entry), {before: [], after: []})
    return slots.get(slotKey(entry))
  }
  for (const entry of before.filter(isEdge)) slot(entry).before.push({byVersion: entry.byVersion, key: packageKey(entry)})
  for (const entry of after.filter(isEdge)) slot(entry).after.push(entry)
  const moved = new Set([...slots.values()].flatMap(({before: was, after: is}) => movedInSlot(was, is)))
  return distinctPackages(after.filter(entry => (isEdge(entry) ? moved.has(entry) : !locked.has(lockedKey(entry)))))
}
