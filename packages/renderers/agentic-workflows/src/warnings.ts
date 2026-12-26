// The extractor's warnings about a workflow (its findings): each worded from the facts it states, and identified by its
// kind and subject, so a comparison pairs it across revisions and draws a changed fact as a value that changed.
import {codeSpan, escapeProse} from '@githubnext/projections-schemas'
import {asText, record} from './facts.js'
import {dataOf} from './sections.js'
import type {WorkflowItem} from './model.js'

type Facts = Record<string, unknown>

/**
 * One of a warning's facts in its sentence: `code` (a release, a field, a file) set as inline code, or `text` (a reason)
 * in words. A fact with `words` reads as the words for its value (`lock-stale`'s `cause`).
 */
export interface FactPart {
  fact: string
  font: 'code' | 'text'
  words?: Readonly<Record<string, string>>
}

/** A piece of a warning's sentence: words (text with inline code), or one of its facts. */
export type Part = string | FactPart

const code = (fact: string): FactPart => ({fact, font: 'code'})
const text = (fact: string, words?: Readonly<Record<string, string>>): FactPart => ({fact, font: 'text', ...(words ? {words} : {})})
/** ` in <file>` when the finding is about an import, nothing when it is about the workflow's own front matter. */
const place = (facts: Facts): Part[] => (facts.file === undefined ? [] : [' in ', code('file')])

/** What changed since a stale lock was compiled (`lock-stale`'s `cause`). */
const staleCauses: Readonly<Record<string, string>> = {
  'front-matter': 'its front matter or imports changed',
  prompt: 'its prompt changed',
}

/**
 * How each kind the extractor states facts for reads: the sentence of its `message`, made from its facts. A kind not
 * here (a stage of a team's own) reads as its `message`.
 */
const wordings: Readonly<Record<string, (facts: Facts) => Part[]>> = {
  'newer-compiler': () => [
    'Compiled by gh-aw ',
    code('compiledWith'),
    ', newer than ',
    code('knownUpTo'),
    ", the release whose front matter this extractor knows: fields it doesn't know are listed as unrecognized.",
  ],
  unrecognized: facts => [
    'gh-aw ',
    code('knownUpTo'),
    " doesn't know ",
    code('field'),
    ...place(facts),
    ": a newer gh-aw's field, or one it rejects.",
  ],
  deprecated: facts => [code('field'), ...place(facts), ' is now ', code('now'), '; `gh aw fix` moves it (', code('codemod'), ').'],
  'lock-missing': () => [code('file'), ' is missing: compile the workflow with `gh aw compile`.'],
  'lock-unverified': () => ['Whether ', code('file'), " is current can't be told: ", text('reason'), '.'],
  'lock-stale': () => [code('file'), ' is stale: ', text('cause', staleCauses), ' since it was compiled; run `gh aw compile`.'],
  invalid: () => ["Its front matter can't be read, so gh-aw can't compile it: ", text('reason')],
}

/** The facts that say what a warning is about, beside its kind: they identify it, and every other fact is a value. */
const subjectFacts = ['file', 'field'] as const

/** One of the extractor's warnings about a revision. */
export interface Warning {
  /**
   * The same in both revisions while the warning still applies: its kind and its subject (`file`, `field`), never its
   * text or its other facts, so a newer release is a value that changed. A warning not worded from its facts is
   * identified by its message. One that repeats another's identity is numbered.
   */
  key: string
  kind: string
  facts: Facts
  /** Its sentence, from its facts; none for a warning that reads as its `message`. */
  parts?: Part[]
  message: string
}

/** A fact as its sentence shows it, or `undefined` when the finding doesn't state it as text it can show. */
function shown(part: FactPart, facts: Facts): string | undefined {
  const value = facts[part.fact]
  if (typeof value !== 'string') return undefined
  if (part.words) return part.words[value]
  return value
}

/** A warning's sentence from its facts, or `undefined` when its kind isn't worded or a fact its sentence needs is missing. */
function partsOf(kind: string, facts: Facts): Part[] | undefined {
  const wording = wordings[kind]
  if (!wording) return undefined
  const parts = wording(facts)
  if (parts.some(part => typeof part !== 'string' && shown(part, facts) === undefined)) return undefined
  return parts
}

/** A fact as text with inline code: code as a code span, words escaped, a reason's backticks as quotes (never code). */
export function factText(part: FactPart, facts: Facts): string {
  const value = shown(part, facts) ?? ''
  return part.font === 'code' ? codeSpan(value) : escapeProse(value.replaceAll('\x60', "'"))
}

/** A fact as its sentence shows it, plain: the value a changed fact's old → new draws. */
export const factValue = (part: FactPart, facts: Facts): string => {
  const value = shown(part, facts) ?? ''
  return part.font === 'code' ? value : value.replaceAll('\x60', "'")
}

/** A warning as text with inline code: its sentence from its facts, or its message. */
export function sentence(warning: Warning): string {
  if (!warning.parts) return warning.message
  return warning.parts.map(part => (typeof part === 'string' ? part : factText(part, warning.facts))).join('')
}

/** An entity's warnings (its findings with a message), each with its identity. */
export function warningsOf(entity: WorkflowItem['entity'] | undefined): Warning[] {
  const findings = dataOf(entity).findings
  const seen = new Map<string, number>()
  const warnings: Warning[] = []
  for (const facts of (Array.isArray(findings) ? findings : []).map(record)) {
    if (typeof facts.message !== 'string') continue
    const kind = asText(facts.kind ?? '')
    const parts = partsOf(kind, facts)
    const subject = parts ? subjectFacts.map(fact => (typeof facts[fact] === 'string' ? facts[fact] : '')) : [facts.message]
    const identity = JSON.stringify([kind, ...subject])
    const count = seen.get(identity) ?? 0
    seen.set(identity, count + 1)
    warnings.push({
      key: count ? `${identity}#${String(count)}` : identity,
      kind,
      facts,
      ...(parts ? {parts} : {}),
      message: facts.message,
    })
  }
  return warnings
}

/**
 * How a warning differs from the other revision's: `added`, `unchanged`, `modified` (the same warning, a fact of it
 * changed: `was` is it there) or `removed` (resolved: `warning` is the before revision's).
 */
export interface WarningChange {
  warning: Warning
  change: 'added' | 'unchanged' | 'modified' | 'removed'
  was?: Warning
}

/** The facts of a warning's sentence that read differently in `was`: what a modified warning draws as old → new. */
export function changedFacts(warning: Warning, was: Warning): Set<string> {
  const facts = (warning.parts ?? []).filter((part): part is FactPart => typeof part !== 'string')
  return new Set(facts.filter(part => factText(part, warning.facts) !== factText(part, was.facts)).map(part => part.fact))
}

/**
 * The after revision's warnings, each new, unchanged or modified against the before revision's, then the before
 * revision's that the change resolved. Without a before revision, each is as it is.
 */
export function warningChanges(before: WorkflowItem['entity'] | undefined, after: WorkflowItem['entity'] | undefined): WarningChange[] {
  const now = warningsOf(after)
  if (!before) return now.map(warning => ({warning, change: 'unchanged'}))
  const old = new Map(warningsOf(before).map(warning => [warning.key, warning]))
  const kept = new Set(now.map(warning => warning.key))
  return [
    ...now.map((warning): WarningChange => {
      const was = old.get(warning.key)
      if (was === undefined) return {warning, change: 'added'}
      if (sentence(was) === sentence(warning)) return {warning, change: 'unchanged'}
      return {warning, change: 'modified', was}
    }),
    ...[...old.values()].filter(warning => !kept.has(warning.key)).map((warning): WarningChange => ({warning, change: 'removed'})),
  ]
}
