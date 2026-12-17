// A declaration's name as its row draws it: the button that selects it.
import {useId, type CSSProperties, type HTMLAttributes} from 'react'
import {identifier} from '@githubnext/projections-renderer-sdk/presentation'
import {BreakableText, HttpMethod} from '@githubnext/projections-renderer-kit/react'

/**
 * A declaration's name, the button that selects it: its compact row's `qualified` name, else its `label`, cut at its
 * end where its column is too narrow. A compact row shows `shown` of its name (from its package down, without its
 * section's route prefix: `rowNames`), which wraps onto as many lines as it needs, broken where the kit's
 * `BreakableText` breaks data text (after `.` and `, `, before a camelCase word or an argument list's `(`), unless its
 * row would otherwise be one line: there `useNameCuts` marks it a density cut, which the stylesheet draws on one line,
 * cut at its start so its end, where names differ, stays. Its markup is the same either way, so which one a row draws,
 * which follows its layout (the width a comparison's status column leaves it), never changes its text or paint, and
 * an unchanged row reads the same in every comparison. Its text is its accessible name, so what it shows is what a
 * voice command says to select it; its whole name is its tooltip, a long segment's too (`BreakableText`'s `title`).
 *
 * A route's name (`method`, `routeMethod`) leads with its method in the kit's pill (`HttpMethod`), beside the button
 * rather than in it, so a name cut at its start never cuts the method; the button shows its path, and is named by the
 * pill and its path together (`aria-labelledby`), so it is still the whole name it shows (`GET /pets`, not `/pets`).
 * In the diff the pill takes its row's change (`change`), as the kit's pill takes the card it stands on: green on an
 * added route, red and struck through on a removed one, fading with the row's `emphasis`. A route whose method alone
 * changed (`was`) shows the kit's change pills, the old method struck through, an arrow, then the new.
 */
export function DeclarationName({
  label,
  qualified,
  shown,
  method,
  change,
  emphasis,
  was,
  select,
  onClick,
}: {
  label: string
  qualified: string | undefined
  shown: string | undefined
  /** A route's request method, which its name starts with (`GET /pets`): drawn as a pill before the rest. */
  method?: string | undefined
  /** The route's own change in the diff, which its pill takes; none elsewhere. */
  change?: 'added' | 'removed' | undefined
  /** How strongly its change shows, 0 to 1 (the row's emphasis). */
  emphasis?: number | undefined
  /** The method it had, where its method alone changed: drawn as the kit's change pills (`HttpMethod`'s `was`). */
  was?: string | undefined
  /** The SDK's selection attributes (`useSelectControl`). */
  select: HTMLAttributes<HTMLButtonElement>
  onClick: () => void
}) {
  const id = useId()
  const text = qualified === undefined ? label : (shown ?? qualified)
  if (method !== undefined && text.startsWith(`${method} `)) {
    return (
      <span className="api-route-name">
        <span
          className="api-route-method"
          id={`${id}-method`}
          {...(change
            ? {'data-route-change': change, 'data-change-hue': change, style: {'--emphasis': emphasis ?? 1} as CSSProperties}
            : {})}
        >
          <HttpMethod method={method} was={was} />
        </span>{' '}
        <NameButton
          label={label}
          qualified={qualified}
          shown={text.slice(`${method} `.length)}
          select={select}
          onClick={onClick}
          labelledBy={`${id}-method ${id}-path`}
          pathId={`${id}-path`}
        />
      </span>
    )
  }
  return (
    <NameButton label={label} qualified={qualified} shown={qualified === undefined ? undefined : shown} select={select} onClick={onClick} />
  )
}

/**
 * The button of `DeclarationName`: what it shows of the name (`shown`, else the whole name), the whole name its title.
 * A route's button is named by its method's pill and itself (`labelledBy`, its own `pathId`).
 */
function NameButton({
  label,
  qualified,
  shown,
  select,
  onClick,
  labelledBy,
  pathId,
}: {
  label: string
  qualified: string | undefined
  shown: string | undefined
  select: HTMLAttributes<HTMLButtonElement>
  onClick: () => void
  labelledBy?: string | undefined
  pathId?: string | undefined
}) {
  const naming = labelledBy === undefined ? {} : {id: pathId, 'aria-labelledby': labelledBy}
  if (qualified !== undefined) {
    return (
      <button
        type="button"
        className="entity-link api-compact-name"
        {...identifier}
        title={qualified}
        {...naming}
        {...select}
        onClick={onClick}
      >
        <BreakableText text={shown ?? qualified} title={qualified} />
      </button>
    )
  }
  return (
    <button type="button" className="entity-link pk-truncate" {...identifier} title={label} {...naming} {...select} onClick={onClick}>
      {shown ?? label}
    </button>
  )
}
