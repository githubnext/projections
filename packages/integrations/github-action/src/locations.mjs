// Where a structural rule's violation is in the code, for its annotation: the file (and line) the extraction's
// evidence cites for the items the violation names, as a repository-relative path.

// The CLI's definition directories (`projections-cli`'s `project::DIRECTORIES`), which a rules file sits in.
const definitionDirectories = ['.github/projections', '.projections']

/** The project a rules file belongs to, repository-relative (`''` for the root): the directory its definitions are in. */
function rulesProject(rulesPath) {
  const directory = rulesPath.slice(0, Math.max(rulesPath.lastIndexOf('/'), 0))
  for (const definitions of definitionDirectories) {
    if (directory === definitions) return ''
    if (directory.endsWith(`/${definitions}`)) return directory.slice(0, -definitions.length - 1)
  }
  return ''
}

/**
 * An evidence `source` (a `/`-separated path relative to the project `project`) as a repository-relative path, or
 * none when it isn't a relative path inside the repository: an absolute path, a URL, a Windows path or a path that
 * climbs out of it. Joined segment by segment, as repository paths are: `.` and empty segments drop, `..` climbs one.
 */
function repositoryPath(project, source) {
  if (typeof source !== 'string' || /^(?:[a-z][\w+.-]*:|\/)/iu.test(source) || source.includes('\\')) return undefined
  const segments = []
  for (const segment of [...project.split('/'), ...source.split('/')]) {
    if (segment === '' || segment === '.') continue
    if (segment !== '..') segments.push(segment)
    else if (segments.pop() === undefined) return undefined
  }
  return segments.length ? segments.join('/') : undefined
}

/**
 * Where a violation is in the code, so its annotation shows in the pull request's diff: the first file the items its
 * evidence names cite (its relationships, then its entities, in the order it lists them), with the line when the
 * extraction records one. `document` is the projection's saved extraction and `rulesPath` its rules file's
 * repository-relative path, whose project the evidence's project-relative sources are joined to. None when no item
 * cites a file in the repository, or there's no extraction to read: the annotation then goes on the rules file.
 * @returns {{file: string, line?: number} | undefined}
 */
export function violationLocation(violation, document, rulesPath) {
  const extraction = document?.extraction
  if (!extraction) return undefined
  const items = new Map([...(extraction.relationships ?? []), ...(extraction.entities ?? [])].map(item => [item.id, item]))
  const project = rulesProject(rulesPath)
  const named = [...(violation.evidence?.relationships ?? []), ...(violation.evidence?.entities ?? [])]
  for (const id of named) {
    for (const evidence of items.get(id)?.evidence ?? []) {
      const file = repositoryPath(project, evidence.source)
      if (!file) continue
      const line = evidence.location?.line
      return Number.isInteger(line) && line > 0 ? {file, line} : {file}
    }
  }
  return undefined
}
