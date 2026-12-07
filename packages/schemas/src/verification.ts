// Reading a verification document (`projections.verification`): what each rule's findings ask of a person, in the
// words `projections enforce` prints. The host reads it here; the GitHub Action, whose scripts have no dependencies,
// keeps a copy (packages/integrations/github-action/src/verification.mjs) that its tests hold to this one.
import type {VerificationResult, VerificationViolation} from './typebox/verification.js'

/**
 * An exception that keeps its rule from passing though nothing violates it: `stale` (it matches no violation),
 * `moved` (stale, but it names items the extraction declares renamed, and recording moves it with its reason) or
 * `loose` (its budget is above the violations it covers).
 */
export interface ExceptionFinding {
  /** The exception's JSON pointer in the rules file. */
  exception: string
  problem: 'stale' | 'moved' | 'loose'
  /** For a moved exception, each renamed ID to its current one. */
  renames?: Record<string, string>
}

/** Formats an ID, pointer or command for the surface: as code in Markdown, as it is in plain text. */
export type Code = (text: string) => string

const plain: Code = text => text
const record = 'projections enforce --record'

/** A rule's stale, moved and loose exceptions, in the order the result lists them. */
export function exceptionFindings(result: Pick<VerificationResult, 'staleExceptions' | 'looseExceptions' | 'movedExceptions'>): ExceptionFinding[] {
  const stale = result.staleExceptions.map((exception): ExceptionFinding => {
    const renames = result.movedExceptions.find(moved => moved.exception === exception)?.renames
    return renames ? {exception, problem: 'moved', renames} : {exception, problem: 'stale'}
  })
  const loose = result.looseExceptions.map((exception): ExceptionFinding => ({exception, problem: 'loose'}))
  return [...stale, ...loose]
}

/** What to do about an exception finding, as a sentence. */
export function exceptionAdvice(finding: ExceptionFinding, code: Code = plain): string {
  switch (finding.problem) {
    case 'moved': {
      const renames = Object.entries(finding.renames ?? {})
        .map(([from, to]) => `${code(from)} → ${code(to)}`)
        .join(', ')
      return `The exception at ${code(finding.exception)} names items the extraction declares renamed (${renames}); ${code(record)} moves it, keeping its reason.`
    }
    case 'stale':
      return `The exception at ${code(finding.exception)} matches no violation: the debt it recorded is gone, so remove it (${code(record)}).`
    case 'loose':
      return `The budget at ${code(finding.exception)} is above the violations it covers: lower it (${code(record)}).`
  }
}

/** A rule's violations no exception accepts. */
export function unexceptedViolations(result: Pick<VerificationResult, 'violations'>): VerificationViolation[] {
  return result.violations.filter(violation => violation.exception === undefined)
}

/**
 * Why the exception that matched a violation didn't accept it (over its budget, or a relationship outside its `via`),
 * as a sentence; none when no exception matched it. `text` formats the evaluator's reason for the surface.
 */
export function rejectionAdvice(violation: Pick<VerificationViolation, 'rejectedBy'>, code: Code = plain, text: Code = plain): string | undefined {
  const rejected = violation.rejectedBy
  return rejected && `The entry at ${code(rejected.exception)} matches but doesn't accept it: ${text(rejected.why)}.`
}
