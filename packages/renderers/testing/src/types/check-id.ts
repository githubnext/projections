// The built-in renderer checks' IDs.

/** A built-in renderer check, by ID; `checkTitles` and `checkDescriptions` describe each. */
export type CheckId =
  | 'neutral-endpoints'
  | 'step-holds'
  | 'highlight-scope'
  | 'diff-changes'
  | 'diff-neutral'
  | 'diff-clipping'
  | 'affordances'
  | 'rings'
  | 'legend'
  | 'summary'
  | 'phone-overflow'
  | 'stage-overflow'
  | 'selection'
  | 'read-only'
  | 'still-controls'
  | 'identifiers'
  | 'stable-layout'
  | 'status-text'
  | 'quiet-endpoints'
  | 'extraction-status'
  | 'card-insets'
  | 'header-counts'
  | 'scope-hidden'
  | 'scope-switch'
  | 'content-top'
  | 'opens-fitted'
  | 'opens-at-start'
  | 'relationships'
  | 'palette'
  | 'stage-surface'
  | 'stage-insets'
  | 'stage-frame'
  | 'foot-clear'
  | 'type-scale'
  | 'spacing'
  | 'nested-accents'
  | 'dashes-removed'
  | 'frame-edges'
  | 'region-insets'
  | 'label-centering'
  | 'centered-pixels'
  | 'link-routes'
  | 'link-craft'
  | 'link-shape'
  | 'status-glyphs'
  | 'touching'
  | 'repeated-headers'
  | 'status-bands'
  | 'pane-marks'
  | 'unchecked-surfaces'
  | 'chip-density'
  | 'mixed-treatments'
  | 'code-font'
  | 'text-breaks'
  | 'kind-lines'
  | 'subject-icons'
  | 'changes-shown'
  | 'change-values'
  | 'label-lines'
  | 'wrap-before-cut'
  | 'drawn-reported'

/**
 * A check's ID under its earlier, UK spelling, which a caller may still name it by.
 *
 * @deprecated Name `label-centering` or `centered-pixels` (deprecations: renderer-testing-uk-names).
 */
export type EarlierCheckId = 'label-centring' | 'centred-pixels'

/** A check as a caller names it: its ID, or until 0.17.0 its earlier spelling (`EarlierCheckId`). */
// eslint-disable-next-line @typescript-eslint/no-deprecated -- The UK-spelled IDs stay until 0.17.0 (deprecations: renderer-testing-uk-names).
export type CheckName = CheckId | EarlierCheckId

/** The ID each earlier spelling names. */
// eslint-disable-next-line @typescript-eslint/no-deprecated -- The UK-spelled IDs stay until 0.17.0 (deprecations: renderer-testing-uk-names).
const earlierCheckIds: Readonly<Record<EarlierCheckId, CheckId>> = {
  'label-centring': 'label-centering',
  'centred-pixels': 'centered-pixels',
}

/** Whether a check's name is an earlier spelling of its ID. */
// eslint-disable-next-line @typescript-eslint/no-deprecated -- The UK-spelled IDs stay until 0.17.0 (deprecations: renderer-testing-uk-names).
const isEarlier = (name: CheckName): name is EarlierCheckId => Object.hasOwn(earlierCheckIds, name)

/** The checks named, by their IDs: an earlier spelling as the check it names, any other name as it is. */
export const currentChecks = (names: readonly CheckName[]): CheckId[] => names.map(name => (isEarlier(name) ? earlierCheckIds[name] : name))
