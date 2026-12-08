import {decodeRunnerResponse, type Pairs} from '@githubnext/projections-schemas/runner'
import type {RefNames} from '../labels.js'
import type {PairList, RevisionPair, SuggestedPair} from './pairs.ts'

/** A pair's revisions; an empty Before is one revision alone. */
const revisions = ({before, after}: RevisionPair): RevisionPair => (before ? {before, after} : {after})

/** `HEAD`'s branch and commit, each when it has one. */
function headNames(head: Pairs['head']): NonNullable<RefNames['head']> {
  return {...(head.branch ? {branch: head.branch} : {}), ...(head.commit ? {commit: head.commit} : {})}
}

/** The repository's names for commits: its branches, tags, `HEAD`, merge base and default branch. */
function refNames(pairs: Pairs): RefNames {
  return {
    branches: pairs.branches.map(({name, commit, current}) => ({name, commit, ...(current ? {current} : {})})),
    tags: pairs.tags.map(({name, commit}) => ({name, commit})),
    head: headNames(pairs.head),
    ...(pairs.mergeBase ? {mergeBase: pairs.mergeBase} : {}),
    ...(pairs.defaultBranch ? {defaultBranch: pairs.defaultBranch} : {}),
  }
}

/**
 * Reads `GET /api/pairs`' body, decoded by its schema: a pair the runner can't compare here (one with an `error`) isn't
 * offered, and a bookmark is labelled by its title.
 */
export function parsePairs(body: unknown): PairList {
  const pairs = decodeRunnerResponse('pairs', body)
  const suggestions: SuggestedPair[] = pairs.suggestions
    .filter(pair => !pair.error)
    .map(pair => ({...revisions(pair), label: pair.label, source: pair.source, identical: pair.identical === true}))
  const bookmarks = pairs.bookmarks.map(bookmark => ({
    ...revisions(bookmark),
    label: bookmark.title || bookmark.id,
    source: 'bookmark' as const,
    id: bookmark.id,
    projection: bookmark.projectionId,
  }))
  return {
    refs: refNames(pairs),
    default: revisions(pairs.default),
    suggestions,
    bookmarks,
    branches: pairs.branches.map(branch => branch.name),
    tags: pairs.tags.map(tag => tag.name),
    head: {...headNames(pairs.head), dirty: pairs.head.dirty},
    ...(pairs.defaultBranch ? {defaultBranch: pairs.defaultBranch} : {}),
  }
}
