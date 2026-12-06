import {useEffect, useMemo, type CSSProperties, type ReactNode} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {identifier, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {RendererControl, RendererProjection} from '@githubnext/projections-renderer-sdk/protocol'
import {changeMark, listCap, statusParts} from '@githubnext/projections-renderer-kit'
import {
  BreakableText,
  ChangeFooter,
  EmptyDomain,
  Fold,
  Identifier,
  Notice,
  Prose,
  useFolds,
  type RendererProps,
  useSelectControl,
} from '@githubnext/projections-renderer-kit/react'
import {comparisonNames, comparisonRows, compactRows, declarationLimit, declarationNoun, limitEntries, revisionRows} from './model.js'
import {breakingFirst, compatibilityOf, reasonText, type Compatibility} from './compatibility.js'
import type {Side} from './signature.js'
import {CompatibilityFooter, CompatibilityNotices} from './compatibility-view.js'
import {Attributes} from './attributes-view.js'
import {DataChanges, DiffSignature, RevisionSignature} from './signature-view.js'
import type {accepts} from './accepts.js'

/** Offered when the comparison is classified: list only its breaking changes. */
export const apiControls = [
  {
    id: 'breakingOnly',
    label: 'Breaking only',
    description: 'Show only declarations whose change breaks consumers',
    type: 'toggle',
    default: false,
  },
] as const satisfies RendererControl[]

/** The declaration's qualified name, when it says more than its label: `old → new` when it changed. */
function Identity({ids, labels}: {ids: string[]; labels: string[]}) {
  if (ids.every((id, index) => id === labels[index])) return null
  return (
    <code className="semantic-id" {...identifier}>
      {ids.length > 1 && ids[0] !== ids[1] ? (
        <>
          <del>
            <BreakableText text={ids[0] ?? ''} />
          </del>
          <span aria-hidden="true"> → </span>
          <span className="sr-only"> now </span>
          <BreakableText text={ids[1] ?? ''} />
        </>
      ) : (
        <BreakableText text={ids.at(-1) ?? ''} />
      )}
    </code>
  )
}

/**
 * One declaration row. In a comparison it ends in a change footer (kit
 * `ChangeFooter`) spanning the row: every row reserves it, and it states the
 * change (`+ Added`, `→ Renamed ~ Modified`) while `emphasis` is above 0.
 */
function Declaration({
  row,
  entity,
  previous,
  emphasis,
  comparing,
  selected,
  onSelect,
  compatibility,
  diff,
  names,
  compact,
  side,
  children,
}: {
  row: EntityChange<Entity>
  entity: Entity
  previous?: Entity | undefined
  emphasis: number
  comparing: boolean
  selected: boolean
  onSelect: (id: string) => void
  compatibility: Compatibility | undefined
  diff: boolean
  /** Qualified names of each revision's declarations, by ID. */
  names: {before: ReadonlyMap<string, string>; after: ReadonlyMap<string, string>}
  /** In a compact list a nested declaration is named by its qualified name alone, on one line. */
  compact: boolean
  /** The revision a pane shows, whose names it uses; none in the diff. */
  side?: Side | undefined
  children: ReactNode
}) {
  const selectControl = useSelectControl()
  const classified = compatibility?.changes.get(row.id)
  const relabelled = previous && previous.label !== entity.label
  const shown = previous ? [previous, entity] : [entity]
  const nameOf = (item: Entity) => (side ? names[side].get(item.id) : (names.after.get(item.id) ?? names.before.get(item.id))) ?? item.id
  const ids = previous ? [names.before.get(previous.id) ?? previous.id, names.after.get(entity.id) ?? entity.id] : [nameOf(entity)]
  // Its qualified name in place of its label, when it names the declaration in both revisions alike.
  const qualified = compact && !relabelled && ids.every(id => id === ids[0]) ? ids[0] : undefined
  return (
    <section className={`api-declaration${selected ? ' selected' : ''}`} data-entity-id={row.id} {...(diff ? changeMark(row) : {})}>
      <div className="api-declaration-name">
        <span className="api-declaration-head">
          {relabelled && (
            <span className="api-previous-label">
              <span className="sr-only">Previously </span>
              <Identifier truncate title={previous.label}>
                <del>{previous.label}</del>
              </Identifier>
              <span aria-hidden="true"> →</span>
            </span>
          )}
          <button
            type="button"
            className="entity-link pk-truncate"
            {...identifier}
            title={qualified ?? entity.label}
            {...selectControl(selected)}
            onClick={() => onSelect(row.id)}
          >
            {qualified ?? entity.label}
          </button>
        </span>
        {!qualified && <Identity ids={ids} labels={shown.map(item => item.label)} />}
      </div>
      <div className="api-declaration-signature">
        {children}
        {diff && classified && (
          <p
            className="api-compatibility-reason"
            data-compatibility={classified.level}
            style={{visibility: emphasis > 0.01 ? 'visible' : 'hidden', opacity: Math.min(1, emphasis)}}
            aria-hidden={emphasis < 0.05}
          >
            <Prose>{reasonText(classified)}</Prose>
          </p>
        )}
      </div>
      {comparing &&
        (compatibility ? (
          <CompatibilityFooter row={row} emphasis={emphasis} classified={classified} diff={diff} />
        ) : (
          <ChangeFooter className="api-declaration-footer" change={row} emphasis={emphasis} />
        ))}
    </section>
  )
}

/**
 * Exported declarations, one row each. In `diff` mode every declaration of
 * both revisions is listed once, in ID order (past the limit, drawing its
 * changes first), with its signature diff and its change status; otherwise (an extraction, or a
 * side-by-side pane at progress 0 or 1) one revision's declarations are
 * listed, and with highlighting each pane marks its side of the changes. In a
 * comparison every row reserves its status, so status never moves a row.
 */
export function ApiView(props: RendererProps<typeof accepts>) {
  const {
    model,
    init,
    diff,
    comparing,
    progress,
    highlighting,
    selectedId,
    onSelect,
    emphasis: emphasisOf,
    controls,
    declareControls,
    scope,
  } = props
  const side: Side = comparing && progress < 0.5 ? 'before' : 'after'
  const compatibility = useMemo(() => (init.mode === 'comparison' ? compatibilityOf(init.comparison.metadata) : undefined), [init])
  useEffect(() => declareControls(compatibility ? apiControls : []), [compatibility, declareControls])
  const breakingOnly = Boolean(compatibility && controls.breakingOnly === true)
  const all = useMemo(() => {
    // Every row stays in order: under the Changes scope, which folds what it doesn't show, and past the limit.
    const ordered = diff ? breakingFirst(comparisonRows(model), compatibility) : revisionRows(model, side)
    return breakingOnly ? ordered.filter(row => compatibility?.changes.get(row.id)?.level === 'breaking') : ordered
  }, [model, diff, side, compatibility, breakingOnly])
  // What the view presents (the Changes scope's, or every row) and, past the limit, what it draws of it: every change,
  // each with the declarations containing it, however many, then the rest up to the limit (kit `listCap`), so the
  // limit only ever leaves out declarations that didn't change.
  const presented = useMemo(() => (scope ? all.filter(row => scope.shown.has(row.id)) : all), [scope, all])
  const cap = useMemo(() => listCap(model, presented, declarationLimit, scope?.changes), [model, presented, scope])
  const drawnIds = cap.include
  // The Changes scope folds each run of declarations it doesn't show (both panes alike, from the union's IDs), and the
  // limit counts only the declarations it draws.
  const shownScope = useMemo(() => {
    if (!scope) return undefined
    const within = (ids: ReadonlySet<string>) => new Set([...ids].filter(id => drawnIds.has(id)))
    return {changes: within(scope.changes), context: within(scope.context), shown: drawnIds}
  }, [scope, drawnIds])
  const rows = presented.filter(row => drawnIds.has(row.id))
  const scopeTotal = presented.length
  const folded = useFolds(shownScope ? all : rows, row => row.id, shownScope)
  const {expand, collapse} = folded
  // The limit counts what is drawn: declarations outside a fold, and an opened fold's run.
  const {entries, drawn} = useMemo(() => limitEntries(folded.entries, declarationLimit, row => cap.kept.has(row.id)), [folded.entries, cap])
  // In scope but past the limit, or opened beyond it: what the notice counts as not drawn.
  const total = shownScope ? folded.entries.filter(entry => entry.type === 'item').length + (scopeTotal - rows.length) : all.length
  const names = useMemo(() => comparisonNames(model), [model])
  // The definition's words for its kinds, as the summary bar counts them (`presentation.kinds.<kind>.noun`).
  const kinds = (init.projection as RendererProjection | undefined)?.kinds
  const noun = (items: readonly EntityChange<Entity>[], count: number) =>
    declarationNoun(
      items.flatMap(row => row[side] ?? row.after ?? row.before ?? []),
      kinds,
      count,
    )
  // One status cell width for every row, from the longest change status this comparison can show.
  const parts = Math.max(1, ...rows.map(row => statusParts(row).length))
  const style = comparing ? ({'--pk-status-width': parts > 1 ? '21ch' : '11ch'} as CSSProperties) : undefined
  const compact = entries.filter(entry => entry.type === 'item').length > compactRows
  return (
    <div className="api-view pk-stage" data-highlighting={highlighting > 0 ? 'on' : 'off'} style={style}>
      <div className="api-panel pk-frame" data-projections-content="">
        {compatibility && <CompatibilityNotices compatibility={compatibility} />}
        <Notice shown={drawn} total={total} noun={noun(all, total)} />
        {/* Folded wholly (a pane whose declarations are all context elsewhere), a pane still lists its folds. */}
        {!(shownScope ? all.length : rows.length) ? (
          breakingOnly ? (
            <EmptyDomain title="No breaking changes">No declaration in this comparison breaks its consumers.</EmptyDomain>
          ) : (
            <EmptyDomain title="No declarations">
              {comparing ? 'Neither revision exports declarations.' : 'This revision exports no declarations.'}
            </EmptyDomain>
          )
        ) : (
          // Without a classification, a comparison's status is a column beside the signature, not a line under it.
          <div
            className="api-declarations"
            {...(comparing && !compatibility ? {'data-status-column': ''} : {})}
            {...(compact ? {'data-density': 'compact'} : {})}
          >
            {entries.map(entry => {
              if (entry.type === 'fold') {
                return (
                  <Fold
                    key={`fold:${entry.key}`}
                    count={entry.items.length}
                    noun={noun(entry.items, entry.items.length)}
                    open={entry.open}
                    onToggle={() => (entry.open ? collapse : expand)(entry.key)}
                  />
                )
              }
              const row = entry.item
              const common = {row, comparing, selected: selectedId === row.id, onSelect, compatibility, diff, names, compact}
              if (diff) {
                return (
                  <Declaration
                    key={row.id}
                    {...common}
                    entity={(row.after ?? row.before)!}
                    previous={row.after && row.before}
                    emphasis={emphasisOf(row)}
                  >
                    <div className="api-signature-line">
                      <DiffSignature row={row} />
                      <Attributes row={row} emphasized={emphasisOf(row) > 0} />
                    </div>
                    <DataChanges row={row} emphasis={emphasisOf(row)} />
                  </Declaration>
                )
              }
              // A held pane's emphasis is the host's highlighting of its own changes (`props.emphasis` knows the pane).
              const emphasis = emphasisOf(row)
              return (
                <Declaration key={row.id} {...common} entity={row[side]!} emphasis={emphasis} side={side}>
                  <div className="api-signature-line">
                    <RevisionSignature row={row} side={side} emphasized={emphasis > 0} />
                    <Attributes row={row} side={side} emphasized={emphasis > 0} />
                  </div>
                </Declaration>
              )
            })}
          </div>
        )}
      </div>
    </div>
  )
}
