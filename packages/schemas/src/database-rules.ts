// The `database/v0` data rules: what tables, views, enums, columns, keys and the relationships between tables carry.
// Part of the domain schemas' data rules (`./domains.ts`).

import type {DataRule} from './domains.js'

/** The typed `data` fields of `database/v0`'s entities and relationships. */
export const databaseRules = [
  {
    schema: 'database/v0',
    collection: 'entities',
    kinds: ['table', 'view', 'enum'],
    fields: {
      namespace: {
        type: 'nullable-string',
        description:
          "The database namespace the item is in: its schema, such as PostgreSQL's `billing`, or what the database calls it (a catalog-qualified `sales.billing`, a MySQL database). Null or absent when the item is in the default one, or it's unknown.",
      },
    },
  },
  {
    schema: 'database/v0',
    collection: 'entities',
    kinds: ['column'],
    fields: {
      type: {
        type: 'text',
        required: true,
        description: "The column's type as the framework or source declares it, such as Prisma's `String` or Django's `CharField`.",
      },
      databaseType: {
        type: 'nullable-string',
        description: "The column's native database type with its arguments, such as `varchar(200)`; null or absent when unknown.",
      },
      nullable: {type: 'boolean', description: 'Whether the column accepts null.'},
      list: {type: 'boolean', description: "Whether the column holds a list of `type` values, such as Prisma's `String[]`."},
      primaryKey: {type: 'boolean', description: "Whether the column is (part of) its table's primary key."},
    },
  },
  {
    schema: 'database/v0',
    collection: 'entities',
    kinds: ['constraint'],
    fields: {
      type: {type: 'string', description: 'The kind of constraint, such as `primary-key`, `unique` or `foreign-key`.'},
      table: {type: 'string', description: "The constrained table's label, when no relationship connects them."},
      columns: {type: 'strings', description: 'The constrained columns, by label.'},
    },
  },
  {
    schema: 'database/v0',
    collection: 'entities',
    kinds: ['primary-key'],
    fields: {
      table: {type: 'string', description: "The keyed table's label, when no relationship connects them."},
      columns: {type: 'strings', description: 'The key columns, by label.'},
    },
  },
  {
    schema: 'database/v0',
    collection: 'relationships',
    kinds: ['foreign-key', 'relation'],
    fields: {
      columns: {type: 'strings', description: 'The dependent table’s columns, by label, when the relationship connects tables.'},
      principalColumns: {type: 'strings', description: 'The referenced columns, by label, in the order of `columns`.'},
    },
  },
] as const satisfies readonly DataRule[]
