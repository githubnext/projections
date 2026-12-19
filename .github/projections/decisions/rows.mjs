// The decisions extraction from the records' facts (record.mjs), as a pipeline of named stages over one context
// (`@githubnext/projections-sdk/extractor`), so a team can insert, replace or drop a stage of its own:
//
//   records       an entity per record, of the kind it declares, by the ID it declares; a record whose ID another
//                 record already took, or that declares none, by its file's name instead (`0027-no-merge-queue`), so
//                 the rules can see both
//   paths         an entity per path a record governs (`path:<glob>`), with how many of the revision's files it
//                 matches and a digest of them
//   supersession  `supersedes`: a record → each existing record its `supersedes` names
//   links         `links-to`: a record → each existing record its `links` or its body link to
//   governance    `governs`: a record → each path its `paths` names
//
// The facts stay as the records write them, `superseded_by` and references to records that don't exist included:
// rules.yaml judges them, and the comparator (comparator.yaml) says what a change to them means.
import {createHash} from 'node:crypto'
import {Context, Pipeline} from '@githubnext/projections-sdk/extractor'
import {
  CONTENTS_DIGITS,
  GOVERNS,
  LINKS_TO,
  PATH_ID_PREFIX,
  PATH_KIND,
  RECORD_KINDS,
  STAGE_GOVERNANCE,
  STAGE_LINKS,
  STAGE_PATHS,
  STAGE_RECORDS,
  STAGE_SUPERSESSION,
  SUPERSEDES,
  UNKNOWN_RECORD_KIND,
} from './constants.mjs'

export {STAGE_GOVERNANCE, STAGE_LINKS, STAGE_PATHS, STAGE_RECORDS, STAGE_SUPERSESSION} from './constants.mjs'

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

/** A stage that adds each relationship `relationships(record, context)` gives for every record. */
function relationshipStage(name, relationships) {
  return {
    name,
    run(context) {
      for (const record of context.analysis.records) {
        for (const item of relationships(record, context)) context.graph.connect(item)
      }
    },
  }
}

/** Each record, as the entity of its kind. */
export const recordsStage = {
  name: STAGE_RECORDS,
  run({analysis: {records, ids}, graph}) {
    for (const record of records) graph.entity(recordEntity(record, ids.get(record.file)))
  },
}

/** Each path a record governs. */
export const pathsStage = {
  name: STAGE_PATHS,
  run({analysis: {records, files, contentOf}, graph}) {
    for (const entity of pathEntities(records, files, contentOf)) graph.entity(entity)
  },
}

/** A record → each record its `supersedes` names that exists. */
export const supersessionStage = relationshipStage(STAGE_SUPERSESSION, (record, {analysis: {ids, recordIds}}) =>
  record.supersedes.filter(id => recordIds.has(id)).map(id => relationship(SUPERSEDES, ids.get(record.file), id, record.file)),
)

/** A record → each record it links to that exists. */
export const linksStage = relationshipStage(STAGE_LINKS, (record, {analysis: {ids}}) =>
  record.references
    .filter(reference => ids.has(reference.file))
    .map(reference => relationship(LINKS_TO, ids.get(record.file), ids.get(reference.file), record.file)),
)

/** A record → each path it governs. */
export const governanceStage = relationshipStage(STAGE_GOVERNANCE, (record, {analysis: {ids}}) =>
  [...new Set(record.paths)].map(glob => relationship(GOVERNS, ids.get(record.file), `${PATH_ID_PREFIX}${glob}`, record.file)),
)

/** The default pipeline: records and paths first, then the relationships between them. */
export const decisionsPipeline = new Pipeline([recordsStage, pathsStage, supersessionStage, linksStage, governanceStage])

/**
 * The context the stages share, from the `records` (record.mjs, in file name order) and the revision's `files`,
 * reading a governed file's content with `contentOf`: its analysis holds them, each record's entity ID by its file
 * (`ids`) and the set of those IDs (`recordIds`).
 */
export function decisionsContext({records, files, contentOf}) {
  const ids = entityIds(records)
  return new Context({records, files, contentOf, ids, recordIds: new Set(ids.values())}, [])
}

/** The extraction's entities and relationships, as `pipeline` (the default one, unless given) draws them. */
export async function extraction({records, files, contentOf, pipeline = decisionsPipeline}) {
  const context = decisionsContext({records, files, contentOf})
  await pipeline.run(context)
  return {entities: context.graph.entities(), relationships: context.graph.relationships()}
}
