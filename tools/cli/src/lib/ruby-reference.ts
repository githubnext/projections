// The Ruby SDK's generated reference page (tools/scripts/reference-docs/ruby-sdk.mjs) shows the gem's VERSION constant.
// The release bump sets it with the gem's, so the page stays what generating it again would write, and the version
// check says when it doesn't.
import {lineOf, type VersionProblem} from './release.ts'
import {readText} from './repo.ts'

/** The page, relative to the repository's root. */
export const rubyReferencePage = 'docs/reference/ruby-extractor-sdk.md'

/** The page's line that shows VERSION, with the version in its group. */
const shownVersion = /^VERSION = "([^"]*)"$/mu

/** The page's text with VERSION set to `next`, or undefined when there's no page. */
export function rubyReferenceAt(root: string, next: string): {before: string; after: string} | undefined {
  const before = readText(root, rubyReferencePage)
  if (before === undefined) return undefined
  return {before, after: before.replace(shownVersion, `VERSION = "${next}"`)}
}

/** A problem when the page shows another VERSION than the release version. */
export function rubyReferenceProblems(root: string, version: string): VersionProblem[] {
  const text = readText(root, rubyReferencePage)
  const shown = text === undefined ? null : shownVersion.exec(text)
  if (text === undefined || !shown || shown[1] === version) return []
  return [
    {
      file: rubyReferencePage,
      line: lineOf(text, shown.index),
      message: `The Ruby SDK's reference shows VERSION ${shown[1] ?? ''}, not the release version ${version}: npm run docs:generate`,
    },
  ]
}
