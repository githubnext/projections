import {parse} from 'yaml'

/** Direct files in the two registry directories, in either a working tree or a Git tree. */
export function registryPaths(paths) {
  return paths.filter(path => /^\.built-ins\/(?:extractors|renderers)\/[^/]+$/u.test(path))
}

/**
 * Collect the per-built-in declarations. The filename owns exactly one identity, so separate built-ins' changes edit
 * separate files. Reject malformed or misplaced declarations before using them to establish the ratchet. A base
 * revision's files (`base`) may predate the parts key's current name, so there the key is whichever one isn't `pending`.
 */
export function registryFromFiles(files, {base = false} = {}) {
  const registry = {parts: {}, pending: []}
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
    const key = base && file && typeof file === 'object' ? (Object.keys(file).find(other => other !== 'pending') ?? 'parts') : 'parts'
    if (
      !file ||
      typeof file !== 'object' ||
      Array.isArray(file) ||
      !file[key] ||
      typeof file[key] !== 'object' ||
      Array.isArray(file[key]) ||
      !Array.isArray(file.pending) ||
      Object.keys(file).some(other => other !== key && other !== 'pending')
    ) {
      problems.push(`${path}: expected parts and pending`)
      continue
    }
    const declared = Object.keys(file[key])
    if (declared.length + file.pending.length !== 1 || (declared[0] ?? file.pending[0]) !== name) {
      problems.push(`${path}: declare exactly ${name}, either under parts or pending`)
      continue
    }
    if (declared.length) registry.parts[name] = file[key][name]
    else registry.pending.push(name)
  }
  return {registry, problems}
}
