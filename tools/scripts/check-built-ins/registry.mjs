import {parse} from 'yaml'

/** Direct files in the two registry directories, in either a working tree or a Git tree. */
export function registryPaths(paths) {
  return paths.filter(path => /^\.built-ins\/(?:extractors|renderers)\/[^/]+$/u.test(path))
}

/**
 * Collect the per-built-in declarations. The filename owns exactly one identity, so separate decompositions edit
 * separate files. Reject malformed or misplaced declarations before using them to establish the ratchet.
 */
export function registryFromFiles(files) {
  const registry = {decomposed: {}, pending: []}
  const problems = []
  for (const [path, text] of files) {
    const match = /^\.built-ins\/(extractors|renderers)\/([a-z0-9]+(?:-[a-z0-9]+)*)\.yaml$/u.exec(path)
    if (!match) {
      problems.push(`${path}: expected .built-ins/<extractors|renderers>/<id>.yaml`)
      continue
    }
    const name = `${match[1]}/${match[2]}`
    let file
    try {
      file = parse(text)
    } catch (error) {
      problems.push(`${path}: invalid YAML: ${error.message}`)
      continue
    }
    if (
      !file ||
      typeof file !== 'object' ||
      Array.isArray(file) ||
      !file.decomposed ||
      typeof file.decomposed !== 'object' ||
      Array.isArray(file.decomposed) ||
      !Array.isArray(file.pending) ||
      Object.keys(file).some(key => key !== 'decomposed' && key !== 'pending')
    ) {
      problems.push(`${path}: expected decomposed and pending`)
      continue
    }
    const declared = Object.keys(file.decomposed)
    if (declared.length + file.pending.length !== 1 || (declared[0] ?? file.pending[0]) !== name) {
      problems.push(`${path}: declare exactly ${name}, either decomposed or pending`)
      continue
    }
    if (declared.length) registry.decomposed[name] = file.decomposed[name]
    else registry.pending.push(name)
  }
  return {registry, problems}
}
