// Writes a synthetic schema of a web application, with a few hub tables (organizations, users, channels, messages)
// that most others reference and chains of dependents several ranks deep: `large-schema.json`, 30 tables beside the
// hubs, whose ranks don't fit a desktop frame and whose links need more lanes than a stack can give them beside a card,
// so it exercises the database renderer's wrapped ranks. `--tables 100` draws a mature application's hundred-odd
// tables, as in a pull request's screenshots. `large-schema-after.json` is a later revision, for an animated
// comparison that stays wrapped (layout-plan.test.mjs scrubs it): three more tables, and one of the first ones dropped
// with the foreign keys to it and their columns. Deterministic: the same files every run.
//
//   node renderers/database/fixtures/make-large-schema.mjs [--tables 30] [--drop <table>] [--out large-schema.json]
//   node renderers/database/fixtures/make-large-schema.mjs --tables 33 --drop billing_entry --out large-schema-after.json
import {writeFileSync} from 'node:fs'
import {parseArgs} from 'node:util'

const {values} = parseArgs({
  options: {tables: {type: 'string', default: '30'}, drop: {type: 'string'}, out: {type: 'string', default: 'large-schema.json'}},
})

const entities = []
const relationships = []
let seed = 20261207
/** A deterministic pseudo-random integer below `limit` (a linear congruential generator). */
const next = limit => {
  seed = (seed * 1103515245 + 12345) % 2147483648
  return seed % limit
}
const types = ['bigint', 'integer', 'boolean', 'text', 'varchar(64)', 'varchar(200)', 'jsonb', 'smallint']
const words = ['name', 'status', 'kind', 'created_at', 'updated_at', 'position', 'description', 'is_active', 'value', 'flags']

/** A table with an `id` key, `extra` plain columns, and a foreign-key column to each of `references`. */
function table(name, extra, references) {
  const id = `table:${name}`
  entities.push({id, kind: 'table', label: name})
  const column = (label, type, nullable = false) => {
    entities.push({id: `column:${name}.${label}`, kind: 'column', label, data: {type, nullable}})
    relationships.push({id: `contains:${name}.${label}`, kind: 'contains', from: id, to: `column:${name}.${label}`})
  }
  column('id', 'bigint')
  entities.push({id: `key:${name}_pkey`, kind: 'primary-key', label: `${name}_pkey`, data: {columns: ['id']}})
  relationships.push({id: `constraint:${name}_pkey`, kind: 'constraint', from: id, to: `key:${name}_pkey`})
  for (let index = 0; index < extra; index++) column(words[(index + name.length) % words.length], types[next(types.length)], next(3) === 0)
  for (const principal of new Set(references)) {
    const label = `${principal.replace(/s$/u, '')}_id`
    column(label, 'bigint', next(4) === 0)
    relationships.push({
      id: `relation:${name}_${label}_fkey`,
      kind: 'relation',
      from: id,
      to: `table:${principal}`,
      data: {columns: [label], principalColumns: ['id'], name: `${name}_${label}_fkey`},
    })
  }
}

// Rank 0 to 2: the hubs.
table('organizations', 6, [])
table('users', 8, ['organizations'])
table('channels', 5, ['organizations', 'users'])
table('messages', 6, ['channels', 'users'])
const ranks = [['organizations'], ['users'], ['channels'], ['messages']]
// Then the other tables, each in the rank after its deepest reference: most reference a hub, some an earlier table.
const areas = ['billing', 'audit', 'analytics', 'settings', 'invites', 'reactions', 'uploads', 'drafts', 'alerts', 'exports']
const things = ['entry', 'event', 'record', 'state', 'count', 'log', 'link', 'rule']
const count = Number(values.tables)
for (let index = 0; index < count; index++) {
  const name = `${areas[index % areas.length]}_${things[Math.floor(index / areas.length) % things.length]}${index >= areas.length * things.length ? '_history' : ''}`
  const hubs = ['organizations', 'users', 'channels', 'messages'].filter(() => next(3) === 0)
  const deeper = ranks.slice(4).flat()
  const earlier = deeper.length && next(2) === 0 ? [deeper[next(deeper.length)]] : []
  const references = [...hubs, ...earlier]
  if (!references.length) references.push('organizations')
  table(name, 2 + next(6), references)
  const rank = Math.max(...references.map(reference => ranks.findIndex(list => list.includes(reference)))) + 1
  ;(ranks[rank] ??= []).push(name)
}

// A dropped table leaves with its columns and keys, and every foreign key to it with the column that held it, as a
// migration that drops a table drops the columns referencing it.
const dropped = values.drop
const referencing = dropped
  ? relationships
      .filter(relationship => relationship.kind === 'relation' && relationship.to === `table:${dropped}`)
      .map(relationship => `column:${relationship.from.slice('table:'.length)}.${relationship.data.columns[0]}`)
  : []
const gone = new Set(
  dropped
    ? [
        ...entities
          .filter(entity => entity.id === `table:${dropped}` || entity.id.startsWith(`column:${dropped}.`) || entity.id === `key:${dropped}_pkey`)
          .map(entity => entity.id),
        ...referencing,
      ]
    : [],
)
const extraction = {
  protocolVersion: 0,
  schema: 'database/v0',
  entities: entities.filter(entity => !gone.has(entity.id)),
  relationships: relationships.filter(relationship => !gone.has(relationship.from) && !gone.has(relationship.to)),
}
writeFileSync(new URL(values.out, import.meta.url), `${JSON.stringify(extraction, null, 2)}\n`)
