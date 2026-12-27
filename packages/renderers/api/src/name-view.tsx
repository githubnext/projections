// A declaration's name as its row draws it: the button that selects it.
import {useId, type HTMLAttributes} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {identifier, labelRuns, runsFormat, type LabelRun} from '@githubnext/projections-renderer-sdk/presentation'
import {BreakableText, HttpMethod, LabelText} from '@githubnext/projections-renderer-kit/react'
import {alignedRuns, runsFrom} from './label-slices.js'
import {leafName} from './leaf-name.js'

/**
 * A declaration's name, the button that selects it: its compact row's `qualified` name, else its `label`, cut at its end
 * where its column is too narrow; either keeps its label's declared runs (`rowNames`, `alignedRuns`), so a label in words is set in
 * words in a list of any length. A compact row shows `shown` of its name (from its package down, without its section's
 * route prefix: `rowNames`). A name in code that ends in its label sets that label apart: what contains the declaration,
 * muted, then its own name in the foreground (`ledgerkit.Entry.` then **`memo`**, `leafName`), so a row reads as its
 * qualified name while the names that tell rows apart stand out. It wraps onto as many lines as it needs, broken where the kit's
 * `BreakableText` breaks data text (after `.` and `, `, before a camelCase word or an argument list's `(`), unless its
 * row would otherwise be one line: there `useNameCuts` marks it a density cut, which the stylesheet draws on one line,
 * cut at its start so its end, where names differ, stays (a split name gives up what contains it first, and its own
 * name only once that is gone). Its markup is the same either way, so which one a row draws,
 * which follows its layout (the width a comparison's status column leaves it), never changes its text or paint, and
 * an unchanged row reads the same in every comparison. Its text is its accessible name, so what it shows is what a
 * voice command says to select it (a split name's is its qualified name, `ledgerkit.Entry.memo`); its whole name is its tooltip, a long segment's too (`BreakableText`'s `title`).
 *
 * A route's name (`method`, `routeMethod`) leads with its method in the kit's pill (`HttpMethod`), beside the button
 * rather than in it, so a name cut at its start never cuts the method; the button shows its path, and is named by the
 * pill and its path together (`aria-labelledby`), so it is still the whole name it shows (`GET /pets`, not `/pets`).
 * In the diff the pill shows its route's own change (`change`) as the row's other changed values do: green on an added
 * route, red and struck through on a removed one. A route whose method alone changed (`was`) shows the kit's change
 * pills, the old method struck through, an arrow, then the new.
 */
export function DeclarationName({
  entity,
  qualified,
  shown,
  runs: shownRuns,
  method,
  change,
  was,
  select,
  onClick,
}: {
  entity: Entity
  qualified: string | undefined
  shown: string | undefined
  /**
   * What a compact row shows of its name (`shown`, else `qualified`) as runs, from its qualified name's runs
   * (`rowNames`); without them, its label's runs where what it shows keeps the label's ends (`alignedRuns`).
   */
  runs?: readonly LabelRun[] | undefined
  /** A route's request method, which its name starts with (`GET /pets`): drawn as a pill before the rest. */
  method?: string | undefined
  /** The route's own change in the diff, which its pill takes; none elsewhere. */
  change?: 'added' | 'removed' | undefined
  /** The method it had, where its method alone changed: drawn as the kit's change pills (`HttpMethod`'s `was`). */
  was?: string | undefined
  /** The SDK's selection attributes (`useSelectControl`). */
  select: HTMLAttributes<HTMLButtonElement>
  onClick: () => void
}) {
  const id = useId()
  const text = qualified === undefined ? entity.label : (shown ?? qualified)
  const runs = qualified === undefined ? labelRuns(entity) : (shownRuns ?? alignedRuns(labelRuns(entity), text))
  if (method !== undefined && text.startsWith(`${method} `)) {
    return (
      <span className="api-route-name">
        <span
          className="api-route-method"
          id={`${id}-method`}
          {...(change ? {'data-route-change': change, 'data-change-hue': change} : {})}
        >
          <HttpMethod method={method} was={was} />
        </span>{' '}
        <NameButton
          entity={entity}
          qualified={qualified}
          runs={runsFrom(runs, `${method} `.length)}
          select={select}
          onClick={onClick}
          labelledBy={`${id}-method ${id}-path`}
          pathId={`${id}-path`}
        />
      </span>
    )
  }
  return <NameButton entity={entity} qualified={qualified} runs={runs} select={select} onClick={onClick} />
}

/**
 * The button of `DeclarationName`: what it shows of the name, as one identifier when that is code whole (a compact
 * name breakable where data text breaks), else run by run (`LabelText`), the whole name its title.
 * A route's button is named by its method's pill and itself (`labelledBy`, its own `pathId`).
 */
function NameButton({
  entity,
  qualified,
  runs,
  select,
  onClick,
  labelledBy,
  pathId,
}: {
  entity: Entity
  qualified: string | undefined
  /** What it shows of the name, as runs of code and text. */
  runs: readonly LabelRun[]
  select: HTMLAttributes<HTMLButtonElement>
  onClick: () => void
  labelledBy?: string | undefined
  pathId?: string | undefined
}) {
  const naming = labelledBy === undefined ? {} : {id: pathId, 'aria-labelledby': labelledBy}
  const inCode = runsFormat(runs) === 'code'
  const text = runs.map(run => run.text).join('')
  // A compact name in code, other than a route's path, sets the declaration's own name apart from what contains it.
  const split = qualified !== undefined && inCode && labelledBy === undefined ? leafName(text, entity.label) : undefined
  if (qualified !== undefined && split) {
    return (
      <button type="button" className="entity-link api-compact-name api-leaf-name" title={qualified} {...select} onClick={onClick}>
        {/* Two values, each code of its own: a line may break between them, never inside either but where code breaks. */}
        <span className="api-container" {...identifier}>
          <BreakableText text={`${split.container}${split.separator}`} title={qualified} />
        </span>
        <span className="api-leaf" {...identifier}>
          <BreakableText text={split.leaf} title={qualified} />
        </span>
      </button>
    )
  }
  if (qualified !== undefined) {
    return (
      <button
        type="button"
        className="entity-link api-compact-name"
        {...(inCode ? identifier : {})}
        title={qualified}
        {...naming}
        {...select}
        onClick={onClick}
      >
        {inCode ? <BreakableText text={text} title={qualified} /> : <LabelText runs={runs} />}
      </button>
    )
  }
  return (
    <button
      type="button"
      className="entity-link pk-truncate"
      {...(inCode ? identifier : {})}
      title={entity.label}
      {...naming}
      {...select}
      onClick={onClick}
    >
      {inCode ? text : <LabelText runs={runs} />}
    </button>
  )
}
