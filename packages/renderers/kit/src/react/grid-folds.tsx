// A card grid's folds: a dozen or more of its cards removed (or added) together, of one kind, drawn as one card that
// counts them and opens in place, as a graph canvas folds them (`foldMassChanges`); and a run of a dozen or more
// unchanged cards drawn as one band across the grid, the Changes scope's `Fold`.
import {createContext, use, useCallback, useMemo, useState} from 'react'
import {entityAliasesAttribute} from '@githubnext/projections-renderer-sdk/interactions'
import {massFoldLabel, massFoldMinimum, massFoldPrefix, type MassStatus} from '../mass-fold.js'
import {foldPrefix} from '../scope-parts.js'
import {changeMark} from '../diff/model.js'
import {ChangeFooter} from './components.js'
import {Fold, FoldGlyph} from './fold.js'
import {useKindNoun} from './kind-nouns.js'

/** A card's slot in its grid (`gridSlot`): its ID, status and kind, kept in place (hidden) while a fold takes it. */
const slotAttribute = 'data-pk-grid-card'
const statusAttribute = 'data-pk-grid-status'
const kindAttribute = 'data-pk-grid-kind'
/** The grid's own folds, which stand in a run rather than break it. */
const ownFolds = '.pk-mass-fold, .pk-grid-band'

/** One of a grid's children in order: a card's slot, or anything else (a Changes scope fold, a note), which breaks a run. */
type GridEntry = {id: string; status: string; kind: string} | null

/** One fold of a grid's cards. */
export interface GridFold {
  /**
   * Its own `data-entity-id`: for a fold of removed or added cards, `massFoldPrefix`, the status, the kind and its
   * first card's ID; for a band of unchanged ones, `foldPrefix`, `grid:` and its first card's ID.
   */
  id: string
  /** `mass`: cards removed (or added) together, in their style; `unchanged`: a run of unchanged cards, as a band. */
  type: 'mass' | 'unchanged'
  status: MassStatus | 'unchanged'
  /** The cards it folds, in the grid's order: their IDs are its `data-entity-aliases` while it is closed. */
  members: readonly string[]
  /** A mass fold's label (`48 jobs removed`); a band's plural noun (`jobs`), which `Fold` counts as unchanged. */
  label: string
  open: boolean
}

interface GridFolds {
  foldOf: (id: string) => GridFold | undefined
  toggle: (fold: string) => void
}

const GridFoldsContext = createContext<GridFolds | undefined>(undefined)

/** Provides a grid's folds to its cards. */
export const GridFoldsProvider = GridFoldsContext

/**
 * What a grid's children say, in order (`GridEntry`), and whether the Changes scope is shown. A single revision (the
 * kit shell's `data-mode`) folds nothing: its cards have no change, however a renderer passes its rows.
 */
function readGrid(element: Element): {key: string; entries: readonly GridEntry[]; scoped: boolean} {
  const scoped = element.closest('[data-scope="changes"]') !== null
  const mode = element.closest('[data-mode]')?.getAttribute('data-mode')
  const children = mode === undefined || mode === 'comparison' ? [...element.children] : []
  const entries = children.flatMap((child): GridEntry[] => {
    if (child.matches(ownFolds)) return []
    const id = child.getAttribute(slotAttribute)
    return [id === null ? null : {id, status: child.getAttribute(statusAttribute) ?? '', kind: child.getAttribute(kindAttribute) ?? ''}]
  })
  return {key: JSON.stringify([scoped, entries]), entries, scoped}
}

/**
 * A grid's folds, read from its children in order as they are drawn (`attach` is the grid element's `ref`): a dozen or
 * more cards of one kind removed (or added) fold into one card in the place of the first (`GridFoldCard`); a run of a
 * dozen or more unchanged cards, nothing else between them, folds into a band across the grid (`GridBand`), except
 * under the Changes scope, which shows its unchanged cards as context. What the person opened stays open.
 */
export function useGridFolds(): {folds: GridFolds; attach: (element: HTMLElement | null) => (() => void) | undefined} {
  const noun = useKindNoun()
  const [read, setRead] = useState<{key: string; entries: readonly GridEntry[]; scoped: boolean}>({key: '', entries: [], scoped: false})
  const [open, setOpen] = useState<ReadonlySet<string>>(() => new Set())
  // The cards as drawn, read once the grid is attached and again whenever its cards change, before the next paint: a
  // folded grid never draws its cards first.
  const attach = useCallback((element: HTMLElement | null) => {
    if (!element) return undefined
    const update = () => {
      const next = readGrid(element)
      setRead(previous => (previous.key === next.key ? previous : next))
    }
    update()
    const observer = new MutationObserver(update)
    observer.observe(element, {childList: true, subtree: true, attributeFilter: [slotAttribute, statusAttribute, kindAttribute]})
    const root = element.closest('.pk')
    if (root) observer.observe(root, {attributeFilter: ['data-scope', 'data-mode']})
    return () => observer.disconnect()
  }, [])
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
  const byId = useMemo(() => {
    const byCard = new Map<string, GridFold>()
    const groups = new Map<string, {status: MassStatus; kind: string; members: string[]}>()
    for (const entry of read.entries) {
      if (entry?.status !== 'removed' && entry?.status !== 'added') continue
      const key = `${entry.status}\n${entry.kind}`
      const group = groups.get(key) ?? {status: entry.status, kind: entry.kind, members: []}
      group.members.push(entry.id)
      groups.set(key, group)
    }
    for (const {status, kind, members} of groups.values()) {
      const [first] = members
      if (first === undefined || members.length < massFoldMinimum) continue
      const id = `${massFoldPrefix}${status}:${kind}:${first}`
      const opened = open.has(id)
      const fold: GridFold = {
        id,
        type: 'mass',
        status,
        members,
        open: opened,
        label: massFoldLabel(members.length, status, noun(kind), opened),
      }
      for (const member of members) byCard.set(member, fold)
    }
    if (!read.scoped) {
      let run: {id: string; kind: string}[] = []
      const flush = () => {
        const [first] = run
        if (first !== undefined && run.length >= massFoldMinimum) {
          const id = `${foldPrefix}grid:${first.id}`
          const kinds = new Set(run.map(card => card.kind))
          const label = kinds.size === 1 ? noun(first.kind).plural : 'items'
          const fold: GridFold = {id, type: 'unchanged', status: 'unchanged', members: run.map(card => card.id), open: open.has(id), label}
          for (const card of run) byCard.set(card.id, fold)
        }
        run = []
      }
      for (const entry of read.entries) {
        if (entry?.status === 'unchanged') run.push(entry)
        else flush()
      }
      flush()
    }
    return byCard
  }, [read, open, noun])
  const foldOf = useCallback((id: string) => byId.get(id), [byId])
  const folds = useMemo(() => ({foldOf, toggle}), [foldOf, toggle])
  return {folds, attach}
}

/** A card's place in its grid: the attributes of its slot, and the fold that takes it, if any. */
export interface GridSlot {
  /** Attributes for the card's element, or the hidden one that keeps its place while a fold takes it. */
  slot: Record<string, string>
  fold: GridFold | undefined
  /** Whether it is the fold's first card, which draws the fold. */
  leads: boolean
  toggle: () => void
}

/**
 * A card's place in its grid (undefined outside one): `row` is the card's change, its `before` or `after` entity giving
 * the kind; a card with no change (one revision) has no status, and no fold takes it.
 */
export function useGridSlot(
  id: string,
  row: {status?: string; before?: {kind?: unknown}; after?: {kind?: unknown}} | undefined,
): GridSlot | undefined {
  const grid = use(GridFoldsContext)
  if (!grid) return undefined
  const entity = row?.status === 'removed' ? row.before : (row?.after ?? row?.before)
  const kind = typeof entity?.kind === 'string' ? entity.kind : ''
  const slot = {[slotAttribute]: id, [statusAttribute]: row?.status ?? '', [kindAttribute]: kind}
  const fold = grid.foldOf(id)
  const toggle = () => {
    if (fold) grid.toggle(fold.id)
  }
  return {slot, fold, leads: fold?.members[0] === id, toggle}
}

/** A band across the grid for a run of unchanged cards: `Fold`, presenting them to the host while closed. */
export function GridBand({fold, onToggle}: {fold: GridFold; onToggle: () => void}) {
  return (
    <Fold
      as="li"
      className="pk-grid-band"
      count={fold.members.length}
      noun={fold.label}
      open={fold.open}
      onToggle={onToggle}
      id={fold.id}
      presents={fold.members}
    />
  )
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
      data-projections-action=""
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
