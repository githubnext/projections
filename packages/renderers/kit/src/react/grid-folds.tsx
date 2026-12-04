// A card grid's folds of mass changes: a dozen or more of its cards removed (or added) together, of one kind, drawn as
// one card that counts them and opens in place, as a graph canvas folds them (`foldMassChanges`).
import {createContext, use, useCallback, useLayoutEffect, useMemo, useState} from 'react'
import {entityAliasesAttribute} from '@githubnext/projections-renderer-sdk/interactions'
import {massFoldLabel, massFoldMinimum, massFoldPrefix, type MassStatus} from '../mass-fold.js'
import {changeMark} from '../diff/model.js'
import {ChangeFooter} from './components.js'
import {FoldGlyph} from './fold.js'
import {useKindNoun} from './kind-nouns.js'

/** What a card tells its grid: whether it is removed or added, and its kind. */
interface GridCard {
  status: MassStatus
  kind: string
}

/** One fold of a grid's cards. */
export interface GridFold {
  /** The fold card's `data-entity-id`: `massFoldPrefix`, the status, the kind and its first card's ID. */
  id: string
  status: MassStatus
  /** The cards it folds, in the grid's order: their IDs are the card's `data-entity-aliases` while it is closed. */
  members: readonly string[]
  label: string
  open: boolean
}

interface GridFolds {
  report: (id: string, card: GridCard | undefined) => void
  foldOf: (id: string) => GridFold | undefined
  toggle: (fold: string) => void
}

const GridFoldsContext = createContext<GridFolds | undefined>(undefined)

/** Provides a grid's folds to its cards: they report themselves, and it folds the runs. */
export const GridFoldsProvider = GridFoldsContext

/**
 * A grid's folds: each card reports its status and kind (`useGridFold`), and a dozen or more cards of one kind removed
 * (or added) fold into one card in the place of the first. What the person opened stays open.
 */
export function useGridFolds(): GridFolds {
  const noun = useKindNoun()
  const [cards, setCards] = useState<ReadonlyMap<string, GridCard>>(() => new Map())
  const [open, setOpen] = useState<ReadonlySet<string>>(() => new Set())
  const report = useCallback(
    (id: string, card: GridCard | undefined) =>
      setCards(previous => {
        const known = previous.get(id)
        if (known?.status === card?.status && known?.kind === card?.kind) return previous
        const next = new Map(previous)
        if (card) next.set(id, card)
        else next.delete(id)
        return next
      }),
    [],
  )
  const toggle = useCallback(
    (fold: string) =>
      setOpen(previous => {
        const next = new Set(previous)
        if (next.has(fold)) next.delete(fold)
        else next.add(fold)
        return next
      }),
    [],
  )
  const folds = useMemo(() => {
    const groups = new Map<string, {card: GridCard; members: string[]}>()
    for (const [id, card] of cards) {
      const key = `${card.status}\n${card.kind}`
      const group = groups.get(key) ?? {card, members: []}
      group.members.push(id)
      groups.set(key, group)
    }
    const byCard = new Map<string, GridFold>()
    for (const {card, members} of groups.values()) {
      const [first] = members
      if (first === undefined || members.length < massFoldMinimum) continue
      const id = `${massFoldPrefix}${card.status}:${card.kind}:${first}`
      const opened = open.has(id)
      const fold = {
        id,
        status: card.status,
        members,
        open: opened,
        label: massFoldLabel(members.length, card.status, noun(card.kind), opened),
      }
      for (const member of members) byCard.set(member, fold)
    }
    return byCard
  }, [cards, open, noun])
  const foldOf = useCallback((id: string) => folds.get(id), [folds])
  return useMemo(() => ({report, foldOf, toggle}), [report, foldOf, toggle])
}

/**
 * A card's fold in its grid, once it has said whether it is removed or added and its kind: undefined outside a grid,
 * and for a card no fold takes. `row` is the card's change (its `before` or `after` entity gives the kind).
 */
export function useGridFold(
  id: string,
  row: {status?: string; before?: {kind?: unknown}; after?: {kind?: unknown}} | undefined,
): {fold: GridFold; toggle: () => void} | undefined {
  const grid = use(GridFoldsContext)
  const status = row?.status === 'removed' || row?.status === 'added' ? row.status : undefined
  const kind = (status === 'removed' ? row?.before?.kind : row?.after?.kind) ?? undefined
  const report = grid?.report
  // Reported before the first paint, so a folded grid never draws its cards first.
  useLayoutEffect(() => {
    if (!report) return undefined
    report(id, status && typeof kind === 'string' ? {status, kind} : undefined)
    return () => report(id, undefined)
  }, [report, id, status, kind])
  const fold = grid?.foldOf(id)
  return fold && grid ? {fold, toggle: () => grid.toggle(fold.id)} : undefined
}

/**
 * The card a fold draws in the place of its first card: `48 jobs removed`, in the removed (or added) style its cards
 * share, a button that opens them in place; open, `Hide 48 removed jobs` before them, which folds them again. Closed,
 * it presents its cards to the host (`data-entity-aliases`), so selecting, hovering or finding one finds it.
 */
export function GridFoldCard({
  fold,
  onToggle,
  emphasis,
  mark,
  presence,
}: {
  fold: GridFold
  onToggle: () => void
  emphasis: number
  mark: Parameters<typeof changeMark>[0] | undefined
  presence: number
}) {
  const style = {
    '--emphasis': emphasis,
    ...(presence < 1 ? {opacity: presence, visibility: presence > 0 ? ('visible' as const) : ('hidden' as const)} : {}),
  }
  const change = {status: fold.status}
  return (
    <li
      className={`pk-entity-card pk-frame pk-mass-fold${mark !== undefined ? ' pk-region' : ''}`}
      data-entity-id={fold.id}
      {...(fold.open ? {} : {[entityAliasesAttribute]: JSON.stringify(fold.members)})}
      data-projections-unit=""
      data-fold={fold.open ? 'open' : 'closed'}
      data-status={mark === undefined && emphasis > 0 ? fold.status : undefined}
      {...(mark !== undefined ? changeMark(mark) : {})}
      style={style}
    >
      <button
        type="button"
        className="pk-entity-card-select pk-mass-fold-button"
        aria-expanded={fold.open}
        title={fold.open ? fold.label : `Show ${fold.label}`}
        onClick={onToggle}
      >
        <span className="pk-entity-card-top">
          <FoldGlyph open={fold.open} />
          <span className="pk-entity-card-label pk-type-title pk-label">{fold.label}</span>
        </span>
      </button>
      <div className="pk-entity-card-foot">
        <ChangeFooter change={change} emphasis={emphasis} />
      </div>
    </li>
  )
}
