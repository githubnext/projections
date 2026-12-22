import './styles.css'
import {useMemo} from 'react'
import {
  createStagedTimeline,
  diffModel,
  type ChangeClassification,
  type ComparisonModel,
  type Entity,
  type SummaryFacts,
} from '@githubnext/projections-sdk/kit'
import {
  CardGrid,
  ContentView,
  EmptyDomain,
  Group,
  useHeldPane,
  useLegend,
  type RendererProps,
  type ViewOptions,
} from '@githubnext/projections-sdk/kit/react'
import {GROUP_ORDER, SEGMENTS} from './constants.js'
import {breakdownOf, mix, testsPerHundred, type Breakdown} from './data.js'
import {BreakdownCard} from './card.js'
import {declaredNouns} from './nouns.js'

const PROJECT = 'project'

/** The project's counts in the host's summary bar: lines by category, proved lines and the test ratio, each with its net change. */
const facts: SummaryFacts = ({model}) => {
  const row = model.entities.find(entry => entry.id === PROJECT)
  if (!row) return []
  const before = breakdownOf(row.before ?? row.after)
  const after = breakdownOf(row.after ?? row.before)
  const comparing = row.before !== undefined && row.after !== undefined && row.before !== row.after
  const figure = (id: string, now: number, was: number, singular: string, plural: string, description: string) => ({
    type: 'fact' as const,
    id,
    count: now,
    noun: {singular, plural},
    ...(comparing && now > was ? {added: now - was} : {}),
    ...(comparing && now < was ? {removed: was - now} : {}),
    description,
  })
  return [
    figure(
      'product',
      after.product,
      before.product,
      'product line',
      'product lines',
      'Lines of shipped code, comments and blank lines left out.',
    ),
    figure(
      'test',
      after.test,
      before.test,
      'test line',
      'test lines',
      'Lines of tests, inline Rust test modules included; fixtures are other.',
    ),
    figure(
      'proved',
      after.proved,
      before.proved,
      'line proved by Verus',
      'lines proved by Verus',
      'Product lines inside verus! blocks of a crate Verus checks.',
    ),
    figure(
      'tests-per-hundred',
      testsPerHundred(after),
      testsPerHundred(before),
      'test line per 100 product lines',
      'test lines per 100 product lines',
      'Test lines for every hundred product lines.',
    ),
  ]
}

export const options: ViewOptions = {nouns: declaredNouns, facts}

const legend = {
  title: 'Lines of code',
  items: SEGMENTS.map(segment => ({label: segment.label, token: segment.token})),
}

const groupOf = (entity: Entity) => (entity.kind === PROJECT ? '' : breakdownOf(entity).group)

/** One drawn card: its row, what it shows and how it is marked. */
interface Item {
  id: string
  row: ComparisonModel['entities'][number]
  shows: Breakdown
  label: string
  group: string
  mark?: ChangeClassification
  presence?: number
}

const groupRank = (group: string) => {
  const index = GROUP_ORDER.indexOf(group)
  return index === -1 ? GROUP_ORDER.length : index
}

/** Items in their sections, the sections in `GROUP_ORDER`, each section's items by label. */
function sections(items: readonly Item[]): [string, Item[]][] {
  const byGroup = new Map<string, Item[]>()
  for (const item of items) byGroup.set(item.group, [...(byGroup.get(item.group) ?? []), item])
  return [...byGroup]
    .map(([group, entries]): [string, Item[]] => [group, entries.toSorted((a, b) => (a.label < b.label ? -1 : 1))])
    .toSorted(([a], [b]) => groupRank(a) - groupRank(b) || (a < b ? -1 : 1))
}

/**
 * The code breakdown: the project's totals, then a card per area in its section, each a bar of its product lines (by
 * how far they are verified) and test lines, then its counts. Diff mode draws the union, a changed card with its
 * Before bar over its After one and every changed count as old → new; side by side shows each revision's own bars;
 * animated grows each bar through its step.
 */
export function View(props: RendererProps) {
  const {model, diff, selectedId, onSelect} = props
  const pane = useHeldPane()
  useLegend(props.reportLegend, legend)
  const timeline = useMemo(() => createStagedTimeline(model, props.schedule), [model, props.schedule])
  const items = useMemo(() => itemsOf(model, diff, timeline, props.progress), [model, diff, timeline, props.progress])

  if (!items.length) return <EmptyDomain>This extraction counts no lines.</EmptyDomain>
  const project = items.find(item => item.id === PROJECT)
  const changes = diff || pane !== undefined
  const card = (item: Item) => (
    <BreakdownCard
      key={item.id}
      id={item.id}
      row={item.row}
      shows={item.shows}
      changes={changes}
      mark={diff ? item.mark : undefined}
      label={item.label}
      whole={item.id === PROJECT}
      emphasis={props.emphasis(item.row)}
      presence={item.presence}
      selected={selectedId === item.id}
      onSelect={onSelect}
    />
  )
  return (
    <ContentView>
      {project && (
        <div className="cb-project">
          <CardGrid label="Whole project">{card(project)}</CardGrid>
        </div>
      )}
      {sections(items.filter(item => item.id !== PROJECT)).map(([group, entries]) => (
        <Group key={group} title={group}>
          <CardGrid label={group}>{entries.map(card)}</CardGrid>
        </Group>
      ))}
    </ContentView>
  )
}

/** Every card to draw: the union in diff mode, else each row as it stands at `progress`, its counts mixed through its step. */
function itemsOf(model: ComparisonModel, diff: boolean, timeline: ReturnType<typeof createStagedTimeline>, progress: number): Item[] {
  if (diff) {
    return diffModel(model).entities.map(entry => ({
      id: entry.id,
      row: entry.row,
      shows: breakdownOf(entry.entity),
      label: entry.entity.label,
      group: groupOf(entry.entity),
      mark: entry.change,
    }))
  }
  return model.entities.map(row => {
    const local = timeline.local(row.id, progress)
    const entity = row.after ?? row.before
    const shows = row.before && row.after ? mix(breakdownOf(row.before), breakdownOf(row.after), local) : breakdownOf(entity)
    return {
      id: row.id,
      row,
      shows,
      label: entity?.label ?? row.id,
      group: entity ? groupOf(entity) : '',
      presence: timeline.presence(row.id, progress),
    }
  })
}
