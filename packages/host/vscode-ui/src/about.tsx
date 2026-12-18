import {comparatorKind, reviewSentence, type ComparisonMade, type ProjectionController} from '@githubnext/projections-host'
import type {Diagnostic} from '@githubnext/projections-schemas'
import {Prose} from './prose.js'
import {uiCodicons} from './codicons.js'
import {rendererLabel} from './features.js'
import {ToolbarPopover, type PopoverControl} from './toolbar-popover.js'
import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import {shortDigestLength} from './constants.js'

/** The default for an optional list prop: one array, so a default never changes between renders. */
const none: readonly never[] = []

/** The comparator's name in its sentence: the default one, a built-in one or a custom one (a comparator file's path). */
function ComparatorName({id}: {id: string}) {
  const kind = comparatorKind(id)
  if (kind === 'default') return 'the default comparator'
  return (
    <>
      the {kind} comparator <code className="phv-code">{id}</code>
    </>
  )
}

/**
 * The sentence for the comparator that produced a comparison, and where it was made (`made`, see `ComparisonMade`), with
 * VS Code's workspace trust codicon.
 */
export function ComparatorLine({
  comparator,
  made = 'here',
  className,
}: {
  comparator: {id: string; digest: string}
  made?: ComparisonMade | undefined
  className?: string
}) {
  const digest = <code className="phv-code">{comparator.digest.slice(0, shortDigestLength)}…</code>
  return (
    <p className={`phv-muted phv-comparator ${className ?? ''}`}>
      <span className={`codicon codicon-${uiCodicons.verified} phv-comparator-icon`} aria-hidden="true" />
      {made === 'with-page' ? (
        <span>
          Compared when this page was made, with <ComparatorName id={comparator.id} /> ({digest}), and checked here against both
          extractions.
        </span>
      ) : (
        <span>
          Compared in this browser with <ComparatorName id={comparator.id} /> ({digest})
          {comparator.id === 'default' ? '' : ', validated against both extractions'}.
        </span>
      )}
    </p>
  )
}

/** Limitations the extractions declare in `metadata.limitations`. */
export function subjectLimitations(p: Pick<ProjectionController, 'subject'>): string[] {
  const {subject} = p
  return [
    ...new Set(
      (subject.mode === 'extraction' ? [subject.extraction] : [subject.before, subject.after]).flatMap(extraction =>
        Array.isArray(extraction.metadata?.limitations)
          ? extraction.metadata.limitations.filter((item): item is string => typeof item === 'string')
          : [],
      ),
    ),
  ]
}

/** The notices About this projection keeps rather than drawing them above the stage; nothing without any. */
export function AboutNotices({notices}: {notices: readonly string[]}) {
  if (notices.length === 0) return null
  return (
    <div className="phv-widget-section">
      <h4 className="phv-section-title">Notices</h4>
      <ul className="phv-info-list" aria-label="Notices">
        {keyed(notices, notice => notice).map(([key, notice]) => (
          <li key={`notice-${key}`} data-severity="notice">
            <span className="codicon codicon-info" aria-hidden="true" />
            <Prose>{notice}</Prose>
          </li>
        ))}
      </ul>
    </div>
  )
}

/**
 * An About action whose widget (VS Code's hover) holds the title, summary, active renderer, comparator, diagnostics and
 * limitations, and the notices it keeps (`notices`, the view's `aboutNotices`).
 */
export function InfoButton({
  projection: p,
  comparator,
  comparisonMade,
  diagnostics = none,
  notices = none,
  control,
}: {
  projection: ProjectionController
  comparator?: {id: string; digest: string} | undefined
  /** Where the comparison was made (`ComparisonMade`); `here` by default. */
  comparisonMade?: ComparisonMade | undefined
  diagnostics?: readonly Diagnostic[] | undefined
  notices?: readonly string[] | undefined
  control?: PopoverControl
}) {
  const {subject} = p
  const counts = subject.mode === 'extraction' ? subject.extraction : subject.after
  const limitations = subjectLimitations(p)
  const errors = diagnostics.some(diagnostic => diagnostic.severity === 'error')
  return (
    <ToolbarPopover
      icon={uiCodicons.info}
      label="About this projection"
      title="About this projection"
      className="phv-info"
      active={errors}
      control={control}
      focusId="info"
    >
      <h3 className="phv-widget-title" tabIndex={-1} data-autofocus="">
        {p.projection.title}
      </h3>
      <p className="phv-muted phv-popover-note">
        <code className="phv-code">{counts.schema}</code> · {counts.entities.length.toLocaleString()} entities ·{' '}
        {counts.relationships.length.toLocaleString()} relationships
        {subject.mode === 'comparison' && subject.review ? ` · ${reviewSentence(subject.review)}` : ''}
      </p>
      <p className="phv-popover-line">
        <span className={`codicon codicon-${uiCodicons.verified} phv-active-icon`} aria-hidden="true" />
        <span>
          <span className="phv-muted">Showing:</span> <strong>{rendererLabel(p)}</strong>
        </span>
      </p>
      {comparator && <ComparatorLine comparator={comparator} made={comparisonMade} />}
      {(diagnostics.length > 0 || limitations.length > 0) && (
        <div className="phv-widget-section">
          <h4 className="phv-section-title">Diagnostics and limitations</h4>
          <ul className="phv-info-list">
            {keyed(diagnostics, diagnostic => `${diagnostic.code}:${diagnostic.path}:${diagnostic.message}`).map(([key, diagnostic]) => (
              <li key={key} data-severity={diagnostic.severity}>
                <span className={`codicon codicon-${diagnostic.severity === 'error' ? 'error' : 'warning'}`} aria-hidden="true" />
                <span>
                  <strong>
                    {diagnostic.severity}: {diagnostic.code}
                  </strong>{' '}
                  <Prose>{diagnostic.message}</Prose> <code className="phv-code">{diagnostic.path}</code>
                </span>
              </li>
            ))}
            {keyed(limitations, limitation => limitation).map(([key, limitation]) => (
              <li key={`limitation-${key}`} data-severity="limitation">
                <span className="codicon codicon-info" aria-hidden="true" />
                <span>{limitation}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <AboutNotices notices={notices} />
    </ToolbarPopover>
  )
}
