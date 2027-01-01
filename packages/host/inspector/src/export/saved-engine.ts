// The engine of a page that presents its document as saved and holds no engine of its own: a pull request artifact,
// whose preview on GitHub runs no WebAssembly and no Workers, and whose size limit leaves no room for the Engine's
// JavaScript build. The CLI asked its own Engine, as it wrote the page, everything presenting the document asks: it
// wrote the document as the Engine loads it (so loading it answers with what it is given) and the answers that aren't
// part of the document (`SavedAnswers`). This computes nothing (decision 0004): it answers for the one document it was
// written with, with what the CLI's Engine answered, and refuses anything else.
import type {
  AttributionSide,
  ComparisonAttribution,
  ComparisonDocument,
  ComparisonReview,
  DefinitionPairing,
  ExtractionDocument,
  Json,
  PairingSide,
  ProjectionEngine,
} from '@githubnext/projections-schemas'
import {EngineTransportError} from '@githubnext/projections-engine/browser'

/**
 * What the CLI's Engine answered about the document that the document doesn't hold: each side's canonical text, in the
 * document's order (`before`, `after`), which a framing page's item digests are taken over (`targetDigests`), and a
 * comparison's pairing, attribution and review.
 */
export interface SavedAnswers {
  canonical?: readonly string[]
  pairing?: DefinitionPairing
  attribution?: ComparisonAttribution
  review?: ComparisonReview
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null
/** Every parsed value is JSON. */
const isJson = (value: unknown): value is Json => value === null || ['string', 'number', 'boolean', 'object'].includes(typeof value)

/** Whether two JSON values are equal: the same value, or arrays and objects with equal members, in any key order. */
export function sameJson(left: unknown, right: unknown): boolean {
  if (left === right) return true
  else if (Array.isArray(left)) {
    return Array.isArray(right) && left.length === right.length && left.every((item, index) => sameJson(item, right[index]))
  } else if (!isRecord(left) || !isRecord(right) || Array.isArray(right)) return false
  else {
    const keys = Object.keys(left)
    return keys.length === Object.keys(right).length && keys.every(key => Object.hasOwn(right, key) && sameJson(left[key], right[key]))
  }
}

/** Refuses what the page can't answer: anything but presenting its own document. */
const refuse = (what: string) => Promise.reject(new EngineTransportError(`This page presents its projection as saved and can't ${what}`))

/** The engine for `document`, which the CLI wrote as its Engine loads it, with the Engine's `answers` about it. */
export function savedEngine(document: ExtractionDocument | ComparisonDocument, answers: SavedAnswers): ProjectionEngine {
  const comparison = document.format === 'projections.comparison' ? document : undefined
  const sides: readonly ExtractionDocument[] = document.format === 'projections.comparison' ? [document.before, document.after] : [document]
  /** Whether `before` and `after` are the comparison's two sides. */
  const theSides = (before: PairingSide | AttributionSide, after: PairingSide | AttributionSide) =>
    comparison !== undefined && sameJson(before, comparison.before) && sameJson(after, comparison.after)
  /** `answer` when `asked` holds and the CLI's Engine gave it, else a refusal to `what`. */
  const answered = <T>(asked: boolean, answer: T | undefined, what: string): Promise<T> =>
    asked && answer !== undefined ? Promise.resolve(answer) : refuse(what)
  return {
    parseJson(json) {
      const parsed: unknown = JSON.parse(json)
      return isJson(parsed) && sameJson(parsed, document) ? Promise.resolve(parsed) : refuse('read another document')
    },
    digest(extraction) {
      const side = sides.find(item => sameJson(item.extraction, extraction))
      return side ? Promise.resolve({extraction: side.extraction, digest: side.digest}) : refuse('digest another extraction')
    },
    validateRevision(revision) {
      const side = sides.find(item => sameJson(item.provenance.revision, revision))
      return side ? Promise.resolve(side.provenance.revision) : refuse('check another revision')
    },
    validateComparison(before, after, saved) {
      const same =
        comparison !== undefined &&
        sameJson(before, comparison.before.extraction) &&
        sameJson(after, comparison.after.extraction) &&
        sameJson(saved, comparison.comparison)
      return same ? Promise.resolve(comparison.comparison) : refuse('check another comparison')
    },
    pair: (before, after) => answered(theSides(before, after), answers.pairing, 'pair other extractions'),
    attribute: (before, after) => answered(theSides(before, after), answers.attribution, 'attribute other extractions'),
    review: saved =>
      answered(
        comparison !== undefined && sameJson(saved.changes, comparison.comparison.changes),
        answers.review,
        'review another comparison',
      ),
    canonicalize(extraction) {
      const index = sides.findIndex(item => sameJson(item.extraction, extraction))
      const side = sides[index]
      const canonical = answers.canonical?.[index]
      return side && canonical !== undefined ? Promise.resolve({canonical, digest: side.digest}) : refuse('canonicalize this extraction')
    },
    normalize: () => refuse('normalize an extraction'),
    decode: () => refuse('decode an extraction'),
    vary: () => refuse('compare extractions of one revision'),
    presence: () => refuse('compare what extractions describe'),
    compare: () => refuse('compare extractions'),
    defaultComparator: () => refuse('name a comparator'),
  }
}
