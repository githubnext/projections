/** Synthetic invoicing schema: the after revision adds an Organizations table that four tables reference. */
/** @returns {import('@githubnext/projections-schemas').Extraction} */
const extraction = (entities, relationships) => ({protocolVersion: 0, schema: 'database/v0', entities, relationships})

export function invoicing({organizations}) {
  const entities = [],
    relationships = []
  const table = (name, columns, {indexes: indexed = [], keys = ['Id'], references = []} = {}) => {
    const id = `table:${name}`
    entities.push({id, kind: 'table', label: name, evidence: [{kind: 'migration', source: `Migrations/${name}.cs`, location: {line: 12}}]})
    for (const [column, type, nullable = false] of columns) {
      entities.push({id: `column:${name}.${column}`, kind: 'column', label: column, data: {type, nullable}})
      relationships.push({id: `contains:${name}.${column}`, kind: 'contains', from: id, to: `column:${name}.${column}`})
    }
    const key = `key:PK_${name}`
    entities.push({id: key, kind: 'primary-key', label: `PK_${name}`, data: {columns: keys}})
    relationships.push({id: `constraint:PK_${name}`, kind: 'constraint', from: id, to: key})
    for (const column of keys) {
      relationships.push({id: `key-column:PK_${name}.${column}`, kind: 'key-column', from: key, to: `column:${name}.${column}`})
    }
    for (const column of indexed) {
      const index = `index:IX_${name}_${column}`
      entities.push({id: index, kind: 'index', label: `IX_${name}_${column}`, data: {columns: [column]}})
      relationships.push({id: `index:${index}`, kind: 'index', from: id, to: index})
      relationships.push({id: `index-column:${index}`, kind: 'index-column', from: index, to: `column:${name}.${column}`})
    }
    for (const [column, principal] of references) {
      relationships.push({
        id: `relation:FK_${name}_${principal}_${column}`,
        kind: 'relation',
        from: id,
        to: `table:${principal}`,
        data: {columns: [column], principalColumns: ['Id'], name: `FK_${name}_${principal}_${column}`},
      })
    }
  }
  const org = organizations ? [['OrganizationId', 'uuid']] : []
  const orgIndex = organizations ? ['OrganizationId'] : []
  const orgReference = organizations ? [['OrganizationId', 'Organizations']] : []
  table('Customers', [['Id', 'uuid'], ['Name', 'character varying(200)'], ['BillingEmail', 'character varying(320)', true], ...org], {
    indexes: orgIndex,
    references: orgReference,
  })
  table(
    'Invoices',
    [
      ['Id', 'uuid'],
      ['Number', 'character varying(32)'],
      ['CustomerId', 'uuid'],
      ['IssuedOn', 'date'],
      ['DueOn', 'date'],
      ['Status', 'character varying(16)'],
      ...org,
    ],
    {indexes: ['CustomerId', 'Number', ...orgIndex], references: [['CustomerId', 'Customers'], ...orgReference]},
  )
  table(
    'InvoiceLines',
    [
      ['Id', 'uuid'],
      ['InvoiceId', 'uuid'],
      ['Description', 'character varying(500)'],
      ['Quantity', 'integer'],
      ['UnitPrice', 'numeric(12,2)'],
    ],
    {indexes: ['InvoiceId'], references: [['InvoiceId', 'Invoices']]},
  )
  table(
    'Users',
    [
      ['Id', 'uuid'],
      ['Email', 'character varying(320)'],
      ['DisplayName', 'character varying(120)'],
      ['CreatedAt', 'timestamp with time zone'],
      ...org,
    ],
    {indexes: ['Email', ...orgIndex], references: orgReference},
  )
  if (organizations) {
    table(
      'Organizations',
      [
        ['Id', 'uuid'],
        ['Name', 'character varying(200)'],
        ['Slug', 'character varying(64)'],
        ['CreatedAt', 'timestamp with time zone'],
      ],
      {indexes: ['Slug']},
    )
  }
  return extraction(entities, relationships)
}

export const before = invoicing({organizations: false})
export const after = invoicing({organizations: true})

/** A column changes type and a nullable column becomes required: restructures without any arrival. */
export const retyped = {
  ...after,
  entities: after.entities.map(entity =>
    entity.id === 'column:Invoices.Number'
      ? {...entity, data: {type: 'character varying(64)', nullable: false}}
      : entity.id === 'column:Customers.BillingEmail'
        ? {...entity, data: {type: 'character varying(320)', nullable: false}}
        : entity,
  ),
}

/** Tag-only change: one index renamed (declared through previousIds) and one added. */
export function indexes(names) {
  return extraction(
    [
      {id: 'table:Events', kind: 'table', label: 'Events'},
      {id: 'column:Events.Id', kind: 'column', label: 'Id', data: {type: 'uuid'}},
      ...names.map(([id, label, previous]) => ({id, kind: 'index', label, ...(previous ? {previousIds: [previous]} : {})})),
    ],
    [{id: 'contains:Events.Id', kind: 'contains', from: 'table:Events', to: 'column:Events.Id'}],
  )
}

/**
 * A table arriving with two single-column indexes whose names are about as long as a desktop card's row, and foreign
 * keys to two tables, so its card takes a rank's share of the frame: at some frame widths the layout wraps a name the
 * browser would fit on one line.
 */
export function signingKeys({added}) {
  const entities = [],
    relationships = []
  const table = (name, columns, indexed = []) => {
    const id = `table:${name}`
    entities.push({id, kind: 'table', label: name})
    for (const [column, type] of columns) {
      entities.push({id: `column:${name}.${column}`, kind: 'column', label: column, data: {type, nullable: false}})
      relationships.push({id: `contains:${name}.${column}`, kind: 'contains', from: id, to: `column:${name}.${column}`})
    }
    for (const column of indexed) {
      const index = `index_${name}_on_${column}`
      entities.push({id: `index:${index}`, kind: 'index', label: index, data: {columns: [column]}})
      relationships.push({id: `has-index:${index}`, kind: 'index', from: id, to: `index:${index}`})
    }
  }
  table('accounts', [
    ['id', 'bigint'],
    ['name', 'string'],
  ])
  table('inboxes', [
    ['id', 'bigint'],
    ['account_id', 'bigint'],
  ])
  if (added) {
    table(
      'member_identity_signing_keys',
      [
        ['id', 'bigint'],
        ['account_id', 'bigint'],
        ['inbox_id', 'bigint'],
        ['public_key', 'text'],
        ['created_at', 'datetime'],
      ],
      ['account_id', 'inbox_id'],
    )
    for (const [column, principal] of [
      ['account_id', 'accounts'],
      ['inbox_id', 'inboxes'],
    ]) {
      relationships.push({
        id: `relation:signing_keys_${column}`,
        kind: 'relation',
        from: 'table:member_identity_signing_keys',
        to: `table:${principal}`,
        data: {columns: [column], principalColumns: ['id']},
      })
    }
  }
  return extraction(entities, relationships)
}

/**
 * An index on `sort_path` that gains a second column (`widened`), `id` unless `column` names another, as a migration
 * recreating it does.
 */
export function platformIndex({widened, column: added = 'id'}) {
  const columns = [['id', 'bigint'], ['name', 'varchar(100)'], ['sort_path', 'text'], ...(added === 'id' ? [] : [[added, 'timestamp']])]
  return extraction(
    [
      {id: 'table:platforms', kind: 'table', label: 'platforms'},
      ...columns.map(([column, type]) => ({
        id: `column:platforms.${column}`,
        kind: 'column',
        label: column,
        data: {type, nullable: false},
      })),
      {
        id: 'index:platforms_sort_path_idx',
        kind: 'index',
        label: 'platforms_sort_path_idx',
        data: {columns: widened ? ['sort_path', added] : ['sort_path']},
      },
    ],
    [
      ...columns.map(([column]) => ({
        id: `contains:platforms.${column}`,
        kind: 'contains',
        from: 'table:platforms',
        to: `column:platforms.${column}`,
      })),
      {id: 'has-index:platforms_sort_path_idx', kind: 'index', from: 'table:platforms', to: 'index:platforms_sort_path_idx'},
    ],
  )
}
