// The comment command's sticky comment, and the checks it makes of the index the compare command wrote before it
// trusts any of it. Repository text is escaped; the body fits GitHub's limit. No dependencies.
import {commentLimit, commitSha, htmlText, markdownCode, markdownText, projectionId} from '../lib.mjs'
import {baseState, invalidBaseField} from './base-state.mjs'
import {invalidPrArtifact, unpublishedLine} from './artifacts.mjs'
import {picture} from './picture.mjs'
import {comparisonRank, invalidRankField, rankLine} from './ranking.mjs'
import {comparedLine, resultLine, tableResult} from './comment-lines.mjs'
import {takesLocale} from '../locale.mjs'
import {commentWords} from '../words.mjs'
import {
  animationName,
  htmlName,
  imageName,
  incompleteProjection,
  listsImages,
  maxChangeText,
  maxNoteText,
  maxNotes,
  maxNotices,
  maxNoticeText,
} from './lib.mjs'

/** Starts the sticky comment, so a later run finds and updates it. */
export const comparisonMarker = '<!-- projections:pull-request-comparison -->'
/** The most projections an index lists: every projection either side's artifact (at most 60 each) has. */
const maxIndexed = 120
const statuses = new Set([
  'changed',
  'unchanged',
  'added',
  'removed',
  'redefined',
  'failed',
  'not-produced',
  'unavailable',
  'error',
  'custom-comparator',
  'withheld',
  'absent',
])

/**
 * Checks an index the compare command wrote before the comment command trusts any of it, throwing on anything
 * unexpected: it comes from an artifact, and the compare command ran a renderer, which is code all the same.
 */
export function checkIndex(index) {
  const fail = why => {
    throw new Error(`The comparison index is invalid: ${why}`)
  }
  if (index?.format !== 'projections.pull-request-comparison' || index.version !== 1) fail('wrong format')
  if (!/^[\w.-]+\/[\w.-]+$/u.test(index.repository ?? '')) fail('no repository')
  if (!Number.isSafeInteger(index.number) || index.number < 1) fail('no pull request number')
  if (!commitSha.test(index.head?.revision ?? '') || !commitSha.test(index.head?.head ?? '')) fail('no head')
  if (!commitSha.test(index.base?.revision ?? '')) fail('no base')
  // Numbers the comment prints as they are: anything else could add Markdown or a mention.
  const count = value => Number.isSafeInteger(value) && value >= 0
  const id = value => Number.isSafeInteger(value) && value > 0
  if (!id(index.head.run) || (index.base.run !== undefined && !id(index.base.run))) fail('a run ID is invalid')
  if (index.locale !== undefined && !takesLocale(index.locale)) fail('the locale is invalid')
  const unranked = invalidRankField(index)
  if (unranked) fail(`${unranked} is invalid`)
  if (typeof index.base.ref !== 'string' || !index.base.ref) fail('no base branch')
  const invalid = invalidBaseField(index.base)
  if (invalid) fail(`base.${invalid} is invalid`)
  if (!Array.isArray(index.projections) || index.projections.length > maxIndexed) fail('no projections')
  for (const projection of index.projections) {
    if (!projectionId.test(projection?.id ?? '')) fail('a projection ID is invalid')
    if (!statuses.has(projection.status)) fail(`${projection.id} has status ${projection.status}`)
    if (projection.counts !== undefined && !['added', 'removed', 'modified'].every(key => count(projection.counts?.[key]))) {
      fail(`${projection.id}'s change counts are invalid`)
    }
    if (!listsImages(projection.id, projection.images, imageName)) fail(`${projection.id} lists an invalid image`)
    if (!listsImages(projection.id, projection.animations, animationName)) fail(`${projection.id} lists an invalid animation`)
    if (
      projection.html !== undefined &&
      (projection.html?.path !== htmlName(projection.id) || !/^[0-9a-f]{64}$/u.test(projection.html?.sha256 ?? ''))
    ) {
      fail(`${projection.id} lists an invalid viewer`)
    }
    if (invalidPrArtifact(projection)) fail(`${projection.id} lists an invalid pull request artifact`)
  }
  return index
}

/**
 * The comment's record of what it shows, on the line after its marker: the pull request head it compared, and the base
 * commit it compared with, `missing` while it waited for one, or `partial` when, in a stack, the base from the pull
 * request below's run left some projections uncompared (`base.withheld`).
 */
export function comparisonState(index) {
  return `<!-- projections:compared head=${index.head.head} base=${baseState(index)} -->`
}

/** What an earlier comment recorded it shows (comparisonState): `{head, base}`, or undefined when it recorded none. */
export function shownState(body) {
  const [, head, base] =
    /^<!-- projections:compared head=([0-9a-f]{40,64}) base=([0-9a-f]{40,64}|missing|partial) -->$/mu.exec(String(body ?? '')) ?? []
  return head ? {head, base} : undefined
}

/** A fenced code block holding any text: its fence is longer than any run of backticks in it. */
function fenced(text) {
  const fence = '`'.repeat(Math.max(3, ...(text.match(/\x60+/gu) ?? []).map(run => run.length + 1)))
  return [`${fence}text`, text, fence]
}

/**
 * Notes as the comment quotes them, after a blank line: at most `count`, each escaped and at most `length` characters,
 * after `label`. None for none.
 */
function quoted(notes, {label = '', count = maxNotes, length = maxNoteText} = {}) {
  const lines = (notes ?? []).slice(0, count).map(note => `> ${label}${markdownText(String(note).slice(0, length))}`)
  return lines.length ? ['', ...lines] : []
}

/** How the comment quotes a compared projection's notices: each whole, as the CLI's text says it (`Note: …`). */
const noticeQuoting = say => ({label: `**${say('action.note')}** `, count: maxNotices, length: maxNoticeText})

/**
 * The sticky comment: each projection the pull request affects, with its images where they were published (else a
 * link to the artifact holding them) and the CLI's list of its changes, then a table of the rest. With the viewers'
 * artifact's URL (`htmlArtifactUrl`), it links the interactive viewers the index lists. Repository text is escaped;
 * everything fits GitHub's limit.
 * @param {any} index The compare command's index (checkIndex).
 * With the artifact command's links (`prArtifacts`, by projection ID), each projection links its pull request artifact;
 * one it couldn't publish this time (`prArtifactsUnpublished`, why by projection ID) says so, and why.
 * With `identity` (comparisonIdentity's line), the comment records the comparison that wrote it after its state.
 * Its own words are in the index's `locale` (English without one), from the Action's catalogs (`catalogs`, for tests).
 * @param {{images?: Record<string, string>, artifactUrl?: string, htmlArtifactUrl?: string, prArtifacts?: Record<string, string>, prArtifactsUnpublished?: Record<string, string>, runUrl?: string, server?: string, limit?: number, identity?: string, catalogs?: Record<string, Record<string, string>>}} [options]
 */
export function comparisonComment(
  index,
  {
    images,
    artifactUrl,
    htmlArtifactUrl,
    prArtifacts,
    prArtifactsUnpublished,
    runUrl,
    server = 'https://github.com',
    limit = commentLimit,
    identity,
    catalogs,
  } = {},
) {
  const say = commentWords(index.locale, catalogs)
  const shown = index.projections.filter(projection => projection.notable)
  const rest = index.projections.filter(projection => !projection.notable)
  const incomplete = rest.some(incompleteProjection)
  const head = [
    comparisonMarker,
    comparisonState(index),
    rankLine(comparisonRank(index)),
    ...(identity ? [identity] : []),
    '### Projections',
    '',
  ]
  if (index.base.missing) {
    const reason = markdownText(String(index.base.missing).slice(0, maxNoteText))
    head.push(say('action.not-compared', {state: index.base.moved ? 'moved' : 'waiting', reason}))
  } else if (shown.length) {
    const ids = shown.map(projection => markdownCode(projection.id)).join(', ')
    head.push(say('action.affects', {count: shown.length, ids}))
    if (incomplete) head.push('', say('action.some-incomplete'))
  } else if (incomplete) {
    head.push(say('action.none-comparable-changed'))
  } else head.push(say('action.nothing-changed'))
  const withImages = shown.filter(projection => projection.images?.length)
  const published = withImages.every(projection => images?.[imageName(projection.id, 'light')])
  if (withImages.length && !published && artifactUrl) head.push('', say('action.images-in-artifact', {url: artifactUrl}))
  // One artifact holds every viewer: an artifact's files can't be linked one by one.
  if (htmlArtifactUrl && shown.some(projection => projection.html)) head.push('', say('action.open-viewers', {url: htmlArtifactUrl}))

  const sections = shown.map(projection => {
    // A heading is Markdown: the title is escaped as Markdown, so it can't add an image or a link.
    const title = projection.title
      ? `${markdownText(projection.title)} (<code>${htmlText(projection.id)}</code>)`
      : `<code>${htmlText(projection.id)}</code>`
    const block = [
      '',
      `#### ${title}`,
      '',
      resultLine(projection, say),
      // A compared projection's notices qualify every change it shows, such as a changed extractor configuration: they
      // lead, under its result and before its images, each as the CLI's text says it (`Note: …`).
      ...quoted(projection.notices, noticeQuoting(say)),
      ...picture(projection, published ? images : undefined, say),
      ...(prArtifacts && Object.hasOwn(prArtifacts, projection.id)
        ? ['', say('action.open-artifacts-tab', {url: prArtifacts[projection.id]})]
        : []),
      ...unpublishedLine(prArtifactsUnpublished, projection.id, runUrl, say),
    ]
    block.push(...quoted(projection.notes))
    const details = projection.text
      ? [
          '',
          `<details><summary>${say('action.changes')}</summary>`,
          '',
          ...fenced(String(projection.text).slice(0, maxChangeText)),
          '',
          '</details>',
        ]
      : []
    return {block, details}
  })
  const table = rest.length
    ? [
        '',
        `<details><summary>${say('action.other-projections', {count: rest.length})}</summary>`,
        '',
        `| ${say('action.table-projection')} | ${say('action.table-result')} |`,
        '| --- | --- |',
        ...rest.map(projection => `| ${markdownCode(projection.id)} | ${tableResult(projection, say)} |`),
        '',
        '</details>',
      ]
    : []
  // Bounded, like everything outside the projections' sections, so the comment fits GitHub's limit.
  const notes = quoted(index.notes)
  const tail = [...notes, '', `<sub>${comparedLine(index, {server, runUrl}, say)}</sub>`]
  // A projection's change list goes first when the comment would be too long, then whole projections.
  const size = lines => lines.join('\n').length + 1
  let budget = limit - size(head) - size(table) - size(tail) - 200
  const body = []
  let omitted = 0
  for (const {block, details} of sections) {
    if (size(block) + size(details) <= budget) {
      body.push(...block, ...details)
      budget -= size(block) + size(details)
    } else if (size(block) <= budget) {
      body.push(...block)
      budget -= size(block)
    } else omitted++
  }
  if (omitted) body.push('', say('action.omitted', {count: omitted}))
  return [...head, ...body, ...table, ...tail].join('\n')
}
