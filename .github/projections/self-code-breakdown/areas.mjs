// Code breakdown, part of extract.mjs: the areas a file belongs to. An area is a workspace member, a Cargo crate or an
// npm package, as the project's root manifests declare them, so the view follows the layout without naming it; a file
// outside every member belongs to the directory beside the members (`packages/comparators/agentic-workflows`) or to
// its top-level directory (`docs`, and `packages` for `packages/comparators/README.md`), and the project's root files
// to `.`.
import {DEFAULT_GROUP, GROUPS, ROOT_AREA} from './constants.mjs'
import {globPattern} from './classify.mjs'

const parent = directory => (directory.includes('/') ? directory.slice(0, directory.lastIndexOf('/')) : '')

/** The member patterns of a root `Cargo.toml`'s `[workspace]` table. */
export function cargoMembers(text) {
  const workspace = /^\[workspace\][^[]*?\bmembers\s*=\s*\[([^\]]*)\]/msu.exec(text ?? '')
  if (!workspace) return []
  const body = workspace[1]
    .split('\n')
    .map(line => line.replace(/#.*$/u, ''))
    .join('\n')
  return [...body.matchAll(/"((?:\\.|[^"\\])*)"/gu)].map(match => match[1])
}

/** The workspace patterns of a root `package.json`. */
export function npmWorkspaces(text) {
  if (!text) return []
  const workspaces = JSON.parse(text).workspaces
  return (Array.isArray(workspaces) ? workspaces : (workspaces?.packages ?? [])).filter(pattern => typeof pattern === 'string')
}

/**
 * The areas of a project's files: `areaOf(file)` and every area's section (`groupOf`). `files` are project-relative;
 * `read` reads one.
 */
export function discoverAreas(files, read) {
  const manifests = new Set()
  for (const file of files) {
    const name = file.slice(file.lastIndexOf('/') + 1)
    if (name === 'Cargo.toml' || name === 'package.json') manifests.add(parent(file))
  }
  const patterns = [...cargoMembers(read('Cargo.toml')), ...npmWorkspaces(read('package.json'))]
    .map(pattern => pattern.replace(/^\.\//u, '').replace(/\/$/u, ''))
    .filter(Boolean)
    .map(globPattern)
  const candidates = [...manifests].filter(directory => directory && patterns.some(pattern => pattern.test(directory)))
  // Longest first, so a nested member (`packages/engine/verified`) wins over the one around it.
  const longestFirst = (a, b) => b.length - a.length || (a < b ? -1 : 1)
  const members = candidates.toSorted(longestFirst)
  const containers = [...new Set(members.map(parent).filter(Boolean))].toSorted(longestFirst)

  function areaOf(file) {
    const member = members.find(directory => file.startsWith(`${directory}/`))
    if (member) return member
    const container = containers.find(directory => file.startsWith(`${directory}/`))
    const rest = container ? file.slice(container.length + 1) : ''
    if (rest.includes('/')) return `${container}/${rest.slice(0, rest.indexOf('/'))}`
    // A file directly in a container (its README) belongs to its top-level directory, with the rest of that directory's loose files.
    return file.includes('/') ? file.slice(0, file.indexOf('/')) : ROOT_AREA
  }

  return {areaOf, members}
}

/** An area's section in the view. */
export function groupOf(area) {
  return GROUPS.find(group => `${area}/`.startsWith(group.prefix))?.title ?? DEFAULT_GROUP
}

/** An area's label: its path below its section's directory (`go-support`, `engine/verified`), or the path itself. */
export function labelOf(area) {
  const group = GROUPS.find(entry => `${area}/`.startsWith(entry.prefix))
  const rest = group ? area.slice(group.prefix.length) : area
  return rest || area
}
