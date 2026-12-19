// The decisions extraction from the records' facts (record.mjs): an entity per record, of the kind it declares, an
// entity per path a record governs, and the relationships between them:
//
//   <ID>          a record, by the ID it declares; a record whose ID another record already took, or that declares
//                 none, by its file's name instead (`0027-no-merge-queue`), so the rules can see both
//   path:<glob>   a path a record governs, with how many of the revision's files it matches and a digest of them
//
//   supersedes    a record → each existing record its `supersedes` names
//   links-to      a record → each existing record its `links` or its body link to
//   governs       a record → each path its `paths` names
//
// The facts stay as the records write them, `superseded_by` and references to records that don't exist included:
// rules.yaml judges them, and the comparator (comparator.yaml) says what a change to them means.
import {createHash} from 'node:crypto'
import {CONTENTS_DIGITS, GOVERNS, LINKS_TO, PATH_ID_PREFIX, PATH_KIND, RECORD_KINDS, SUPERSEDES, UNKNOWN_RECORD_KIND} from './constants.mjs'

/** A glob as the records' `paths` write them: `*` within a path segment, `**` across them, `?` one character. */
export function globPattern(glob) {
  let pattern = ''
  for (let index = 0; index < glob.length; index++) {
    const char = glob.charAt(index)
    if (char === '*' && glob[index + 1] === '*') {
      const slash = glob[index + 2] === '/'
      pattern += slash ? '(?:.*/)?' : '.*'
      index += slash ? 2 : 1
    } else if (char === '*') pattern += '[^/]*'
    else if (char === '?') pattern += '[^/]'
    else pattern += /[.+^${}()|[\]\\]/u.test(char) ? `\\${char}` : char
  }
  return new RegExp(`^${pattern}$`, 'u')
}

const sha256 = content => createHash('sha256').update(content).digest('hex')

/** Each record's entity ID: the ID it declares, unless an earlier record (by file name) took it; else its file's name. */
function entityIds(records) {
  const taken = new Set()
  return new Map(
    records.map(record => {
      const claims = record.id !== undefined && !record.id.startsWith(PATH_ID_PREFIX) && !taken.has(record.id)
      if (claims) taken.add(record.id)
      return [record.file, claims ? record.id : record.name.replace(/\.md$/u, '')]
    }),
  )
}

const at = file => ({kind: 'source', source: file})
const relationship = (kind, from, to, evidence) => ({
  id: `${kind}:${from}->${to}`,
  kind,
  from,
  to,
  confidence: 'authoritative',
  evidence: [at(evidence)],
})

/** A record's entity: the fields it declares, its sections, Decision section, rejected alternatives and references. */
function recordEntity(record, id) {
  const {name: _name, ...facts} = record
  return {
    id,
    kind: RECORD_KINDS.includes(record.kind) ? record.kind : UNKNOWN_RECORD_KIND,
    label: record.title ?? record.name,
    confidence: 'authoritative',
    data: {...facts, rejectedAlternatives: record.alternatives.length},
    evidence: [at(record.file)],
  }
}

/**
 * The paths the records govern: how many of the revision's `files` each glob matches, and `contents`, a digest of those
 * files' paths and contents (`contentOf(file)`), so a change to a governed file changes its path.
 */
function pathEntities(records, files, contentOf) {
  const fileDigests = new Map()
  const fileDigest = file => {
    if (!fileDigests.has(file)) fileDigests.set(file, sha256(contentOf(file)))
    return fileDigests.get(file)
  }
  const globs = [...new Set(records.flatMap(record => record.paths))].toSorted()
  return globs.map(glob => {
    const pattern = globPattern(glob)
    const matched = files.filter(file => pattern.test(file))
    const listing = matched.map(file => `${file}\0${fileDigest(file)}\n`).join('')
    return {
      id: `${PATH_ID_PREFIX}${glob}`,
      kind: PATH_KIND,
      label: glob,
      confidence: 'authoritative',
      data: {glob, files: matched.length, ...(matched.length ? {contents: sha256(listing).slice(0, CONTENTS_DIGITS)} : {})},
      evidence: records.filter(record => record.paths.includes(glob)).map(record => at(record.file)),
    }
  })
}

/** The relationships a record declares, to records and paths that exist. */
function recordRelationships(record, from, idOf, entityOfFile) {
  const supersedes = record.supersedes.filter(id => idOf.has(id)).map(id => relationship(SUPERSEDES, from, id, record.file))
  const links = record.references
    .filter(reference => entityOfFile.has(reference.file))
    .map(reference => relationship(LINKS_TO, from, entityOfFile.get(reference.file), record.file))
  const governs = [...new Set(record.paths)].map(glob => relationship(GOVERNS, from, `${PATH_ID_PREFIX}${glob}`, record.file))
  return [...supersedes, ...links, ...governs]
}

/**
 * The extraction's entities and relationships from the `records` (record.mjs, in file name order) and the revision's
 * `files`, reading a governed file's content with `contentOf`.
 */
export function extraction({records, files, contentOf}) {
  const ids = entityIds(records)
  const idOf = new Set(ids.values())
  const entities = [...records.map(record => recordEntity(record, ids.get(record.file))), ...pathEntities(records, files, contentOf)]
  const relationships = records.flatMap(record => recordRelationships(record, ids.get(record.file), idOf, ids))
  const unique = new Map(relationships.map(item => [item.id, item]))
  return {entities, relationships: [...unique.values()]}
}
