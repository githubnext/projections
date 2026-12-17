import {useEffect, useMemo, type ReactNode} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'
import {
  DataTable,
  EmptyDomain,
  Group,
  Icon,
  Prose,
  Replacement,
  useTableProps,
  ValueList,
  type DataTableColumn,
  type RendererProps,
} from '@githubnext/projections-renderer-kit/react'
import type {TableRow} from '@githubnext/projections-renderer-kit'
import type {accepts} from './accepts.js'
import {apiControls} from './controls.js'
import {breakingFirst, compatibilityLabels, compatibilityOf, reasonText, type Compatibility} from './compatibility.js'
import {CompatibilityNotices} from './compatibility-view.js'
import {
  descriptionOf,
  estimatorOf,
  mcpKindOf,
  mcpKinds,
  mcpSections,
  mimeTypeOf,
  paneParameterChanges,
  parameterChanges,
  parametersOf,
  parameterText,
  textField,
  tokensOf,
  totalTokens,
  type ChangedItem,
  type McpSection,
} from './mcp.js'
import {detailChanges, fieldChanges} from './mcp-fields.js'

type Props = RendererProps<typeof accepts>
type Side = 'before' | 'after'

/** One version of a row as a table draws it: the entity one revision has, and the row it belongs to. */
interface Item {
  entity: Entity
  row: EntityChange<Entity>
}

const toItemRow = (row: EntityChange<Entity>): TableRow<Item> => ({
  id: row.id,
  status: row.status,
  renamed: row.renamed,
  before: row.before && {entity: row.before, row},
  after: row.after && {entity: row.after, row},
})

/** The words for the estimated tokens a section's definitions add up to. */
const tokenUnit = 'estimated tokens'

/** Whether a row changed in place, so its two versions' fields can be told apart: added and removed rows are marked whole. */
const modifiedInPlace = (row: EntityChange<Entity>): boolean => Boolean(row.before && row.after) && row.status !== 'unchanged'

/** A list of changed items, or the items of one version, as code. */
function Parameters({items, label}: {items: ChangedItem[]; label: string}) {
  if (!items.length) return null
  return <ValueList label={label} font="code" layout="stack" items={items} />
}

/**
 * A row's description: in a comparison of a declaration changed in place, a word diff of its description and a line for
 * each other field of its definition that changed (its title, annotations or output), each old and new; otherwise its
 * description as it is.
 */
function Description({item, comparing}: {item: Item; comparing: boolean}): ReactNode {
  const {row} = item
  if (!comparing || !row.before || !row.after || !modifiedInPlace(row)) return descriptionOf(item.entity)
  const items = [
    ...descriptionChange(row.before, row.after),
    ...fieldChanges(row.before, row.after),
    ...detailChanges(row.before, row.after),
  ]
  if (!items.length) return null
  return <ValueList label="Definition" layout="lines" items={items} />
}

/** A description across a change: none, the same in both versions, or its old and new wording. */
function descriptionChange(before: Entity, after: Entity): ChangedItem[] {
  const was = descriptionOf(before)
  const now = descriptionOf(after)
  if (was !== now) return [{key: 'description', label: now ?? '', was: was ?? '', change: 'modified'}]
  return now ? [{key: 'description', label: now}] : []
}

/** The revision a held pane shows, whose totals it says; none in the diff or for one extraction. */
function heldSide(comparing: boolean, diff: boolean, progress: number): Side | undefined {
  if (!comparing || diff) return undefined
  return showsAfter(progress) ? 'after' : 'before'
}

/** A change's compatibility: its level's icon and word, and the reason under them, never color alone. */
function Classification({compatibility, id}: {compatibility: Compatibility; id: string}) {
  const classified = compatibility.changes.get(id)
  if (!classified) return null
  const {icon, label} = compatibilityLabels[classified.level]
  return (
    <span className="api-mcp-compatibility" data-compatibility={classified.level}>
      <span className={`api-compatibility ${classified.level}`}>
        <Icon name={icon} />
        <span className="pk-label">{label}</span>
      </span>
      <span className="api-mcp-reason">
        <Prose>{reasonText(classified)}</Prose>
      </span>
    </span>
  )
}

/**
 * A changed declaration's parameters: in the diff, both revisions' with each change; in a held pane (`side`), only its
 * own revision's, with their changes.
 */
function changedParameters(row: EntityChange<Entity>, side: Side | undefined): ChangedItem[] {
  return side ? paneParameterChanges(row.before, row.after, side) : parameterChanges(row.before, row.after)
}

/** A section's columns: the declaration, its parameters or address, its description, its estimated tokens and, in a classified diff, its compatibility. */
function columnsOf(
  section: McpSection,
  comparing: boolean,
  side: Side | undefined,
  compatibility: Compatibility | undefined,
): DataTableColumn<Item>[] {
  const columns: DataTableColumn<Item>[] = [{id: 'name', label: section.heading, value: item => item.entity.label, font: 'code'}]
  if (section.parameters) {
    const label = section.parameters
    columns.push({
      id: 'parameters',
      label,
      value: item => parametersOf(item.entity).map(parameterText).join(', '),
      // A declaration changed in place lists its parameters' changes itself, so the table draws no value change of its own.
      render: item => {
        const items =
          comparing && modifiedInPlace(item.row)
            ? changedParameters(item.row, side)
            : parametersOf(item.entity).map(parameter => ({key: parameter.name, label: parameterText(parameter)}))
        return <Parameters items={items} label={label} />
      },
      changed: () => false,
      wrap: true,
      sort: false,
    })
  }
  if (section.address) {
    const {label, field} = section.address
    columns.push({id: 'address', label, value: item => textField(item.entity, field), font: 'code'})
    columns.push({id: 'mimeType', label: 'MIME type', value: item => mimeTypeOf(item.entity), font: 'code'})
  }
  columns.push({
    id: 'description',
    label: 'Description',
    value: item => descriptionOf(item.entity),
    render: item => <Description item={item} comparing={comparing} />,
    changed: () => false,
    wrap: true,
    sort: false,
  })
  columns.push({id: 'tokens', label: 'Estimated tokens', value: item => tokensOf(item.entity), sort: 'number'})
  if (compatibility) {
    columns.push({
      id: 'compatibility',
      label: 'Compatibility',
      value: item => compatibility.changes.get(item.row.id)?.level,
      render: item => <Classification compatibility={compatibility} id={item.row.id} />,
      changed: () => false,
      wrap: true,
      sort: false,
    })
  }
  return columns
}

/** A section's estimated tokens: one revision's, or in a comparison where they differ, the old and new totals. */
function TokenTotal({
  rows,
  comparing,
  side,
  locale,
}: {
  rows: EntityChange<Entity>[]
  comparing: boolean
  side: Side | undefined
  locale: string
}) {
  const format = new Intl.NumberFormat(locale)
  const total = (of: Side) => totalTokens(rows.flatMap(row => row[of] ?? []))
  const was = total('before')
  const now = total('after')
  if (!comparing || was === now) return <>{`${format.format(side === 'before' ? was : now)} ${tokenUnit}`}</>
  if (side) return <>{`${format.format(side === 'before' ? was : now)} ${tokenUnit}`}</>
  return (
    <>
      <Replacement
        text
        was={<del>{format.format(was)}</del>}
        now={
          <span>
            <span className="sr-only"> now </span>
            {format.format(now)}
          </span>
        }
      />{' '}
      {tokenUnit}
    </>
  )
}

/** One kind of declaration as a table: a row each, its change status at the end of its name (placement A). */
function Section({
  props,
  section,
  rows,
  compatibility,
  side,
}: {
  props: Props
  section: McpSection
  rows: EntityChange<Entity>[]
  compatibility: Compatibility | undefined
  side: Side | undefined
}) {
  // The rows keep their own order, breaking first in a classified diff, so the headings don't sort.
  const {sort: _sort, onSortChange: _onSortChange, ...table} = useTableProps(props, `mcp-${section.kind}`)
  const classified = props.diff ? compatibility : undefined
  const columns = useMemo(() => columnsOf(section, props.comparing, side, classified), [section, props.comparing, side, classified])
  const items = useMemo(() => rows.map(toItemRow), [rows])
  return (
    <Group
      title={section.title}
      icon={section.icon}
      meta={<TokenTotal rows={rows} comparing={props.comparing} side={side} locale={props.locale} />}
      className="api-section"
    >
      <DataTable {...table} statusPlacement="heading" label={section.title} noun={section.noun.plural} columns={columns} rows={items} />
    </Group>
  )
}

/**
 * An MCP server's surface: a table per kind of declaration it lists (tools, prompts, resources, resource templates),
 * each row its name with its change status at the end (placement A), its inputs, arguments or address, its description
 * and its definition's estimated tokens. In a comparison a declaration changed in place states each change inline: its
 * parameters added, removed and retyped, a word diff of its description, and each other field old and new; in a
 * classified diff, why it does or doesn't break a client.
 */
export function McpView(props: Props) {
  const {model, init, diff, comparing, progress, controls, declareControls} = props
  const compatibility = useMemo(() => (init.mode === 'comparison' ? compatibilityOf(init.comparison.metadata) : undefined), [init])
  useEffect(() => declareControls(compatibility ? apiControls : []), [compatibility, declareControls])
  const breakingOnly = Boolean(compatibility && controls.breakingOnly === true)
  // A held pane's totals are its own revision's; the diff's are both.
  const side = heldSide(comparing, diff, progress)
  const sections = useMemo(() => {
    const ordered = breakingFirst(
      model.entities.toSorted((a, b) => a.id.localeCompare(b.id)),
      diff ? compatibility : undefined,
    )
    const listed = breakingOnly ? ordered.filter(row => compatibility?.changes.get(row.id)?.level === 'breaking') : ordered
    return mcpKinds
      .map(kind => ({section: mcpSections[kind], rows: listed.filter(row => mcpKindOf(row.after ?? row.before) === kind)}))
      .filter(({rows}) => rows.length > 0)
  }, [model, diff, compatibility, breakingOnly])
  const estimator = estimatorOf(model.after.entities[0] ?? model.before.entities[0])
  return (
    <div className="api-view api-mcp pk-stage" data-projections-content="" data-estimator={estimator}>
      {compatibility && compatibility.notices.length > 0 && (
        <div className="api-panel pk-frame">
          <CompatibilityNotices compatibility={compatibility} />
        </div>
      )}
      {sections.length ? (
        sections.map(({section, rows}) => (
          <Section key={section.kind} props={props} section={section} rows={rows} compatibility={compatibility} side={side} />
        ))
      ) : (
        <EmptyDomain title={breakingOnly ? 'No breaking changes' : 'Nothing listed'}>
          {breakingOnly ? 'No change in this comparison breaks a client.' : 'The server lists no tools, prompts or resources.'}
        </EmptyDomain>
      )}
    </div>
  )
}
