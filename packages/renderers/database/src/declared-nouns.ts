import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The database renderer's words for every kind the schema extractors emit: cards first; the relationships that only
 * attach columns, keys and enums to a table, or a key to the table it references, are structure. Foreign keys are
 * `foreign-key` or `relation` relationships.
 */
export const declaredNouns = {
  table: {singular: 'table', plural: 'tables'},
  view: {singular: 'view', plural: 'views'},
  column: {singular: 'column', plural: 'columns'},
  'primary-key': {singular: 'primary key', plural: 'primary keys'},
  'relationships:foreign-key': {singular: 'foreign key', plural: 'foreign keys'},
  relation: {singular: 'foreign key', plural: 'foreign keys'},
  'entities:index': {singular: 'index', plural: 'indexes'},
  'entities:constraint': {singular: 'constraint', plural: 'constraints'},
  'unique-key': {singular: 'unique key', plural: 'unique keys'},
  'check-constraint': {singular: 'check constraint', plural: 'check constraints'},
  'many-to-many': {singular: 'many-to-many relationship', plural: 'many-to-many relationships'},
  enum: {singular: 'enum', plural: 'enums'},
  extension: {singular: 'extension', plural: 'extensions'},
  references: false,
  'relationships:index': false,
  'relationships:constraint': false,
  contains: false,
  constrains: false,
  'enum-type': false,
  'index-column': false,
  'key-column': false,
} as const satisfies DeclaredNouns
