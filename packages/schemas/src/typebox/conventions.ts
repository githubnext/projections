import Type from 'typebox'
import {maxConventionFields, maxConventionHookLength, maxConventionNameLength} from '../constants.js'
import {annotated, Closed, define, Dictionary} from './support.js'

const document = 'conventions'

/** A name a convention gives: a data key or a documentation tag. */
const nameBody = {
  type: 'string',
  minLength: 1,
  maxLength: maxConventionNameLength,
  pattern: '^[A-Za-z][A-Za-z0-9_.-]*$',
}

/**
 * A CEL hook, which built-ins no longer take: kept in v0 so the schema stays additive, and removed before 1.0. A
 * definition that gives one fails to load, pointing at a stage in the team's own language.
 */
export const ConventionHookSchema = define(
  document,
  'hook',
  Type.String({
    minLength: 1,
    maxLength: maxConventionHookLength,
    pattern: '\\S',
    deprecated: true,
    description:
      'Removed: built-ins reject a CEL hook; use a stage in your own language instead. Kept in this schema so it stays additive, until it is removed before 1.0.',
  }),
)

/** A documentation tag, without its `@`. */
export const DocumentationTagSchema = define(
  document,
  'documentationTag',
  Type.Unsafe<string>({
    ...nameBody,
    description:
      'A documentation tag, without its `@`: `pii` for a `/// @pii` line. The field is `true` for the tag alone and its text for a tag with text (`/// @owner payments` is `"payments"`), and absent without the tag.',
  }),
)

/**
 * The shared `fields` section, for a built-in whose items are of `kinds`: each entry's key is the data key, drawn on
 * the kinds `on` names, from a `tag`. A `value` hook is removed, and built-ins reject it.
 */
function fields(name: string, kinds?: string[]) {
  const kind = kinds ? Type.Unsafe<string>({enum: kinds}) : Type.String({minLength: 1})
  const on = Type.Array(kind, {
    minItems: 1,
    uniqueItems: true,
    description: 'The kinds of item it is drawn on, as the extraction names them.',
  })
  const field = Type.Union(
    [
      Closed({on, tag: DocumentationTagSchema}, {required: ['on', 'tag'], description: 'Data: the value of a documentation tag.'}),
      Closed(
        {
          on,
          value: annotated(ConventionHookSchema, {
            description: 'Removed: built-ins reject a `value` hook; use a stage in your own language instead.',
          }),
        },
        {required: ['on', 'value'], deprecated: true, description: 'Removed: a CEL hook, which built-ins reject.'},
      ),
    ],
    {description: 'A data field: the kinds of item it is drawn on, and the documentation tag that gives its value.'},
  )
  return define(
    document,
    name,
    Dictionary(field, {
      maxProperties: maxConventionFields,
      propertyNames: nameBody,
      description: 'Data fields the built-in draws on its items, each by its data key, which must not be one the built-in draws itself.',
    }),
  )
}

/** A naming rule: data. A `name` hook is removed, and built-ins reject it. */
export const NamingRuleSchema = define(
  document,
  'namingRule',
  Type.Union(
    [
      Closed(
        {
          prefix: Type.Optional(Type.String({maxLength: maxConventionNameLength, description: 'Text before the name.'})),
          suffix: Type.Optional(Type.String({maxLength: maxConventionNameLength, description: 'Text after the name.'})),
          case: Type.Optional(
            Type.Unsafe<string>({
              enum: ['snake', 'camel', 'pascal'],
              description: "The case the ORM's name is put in, before the prefix and suffix.",
            }),
          ),
        },
        {minProperties: 1, description: "Data: the ORM's name, in a case, between a prefix and a suffix."},
      ),
      Closed(
        {
          name: annotated(ConventionHookSchema, {
            description: 'Removed: built-ins reject a `name` hook; use a stage in your own language instead.',
          }),
        },
        {required: ['name'], deprecated: true, description: 'Removed: a CEL hook, which built-ins reject.'},
      ),
    ],
    {description: 'How the names the ORM derives are named.'},
  ),
)

/** The shared database `naming` section. */
export const NamingSchema = define(
  document,
  'naming',
  Closed(
    {tables: Type.Optional(NamingRuleSchema), columns: Type.Optional(NamingRuleSchema)},
    {
      description:
        'How the ORM names the tables and columns it derives from names in code, after its own default and never where the schema states a name. Shared by the database built-ins whose ORM has a naming layer.',
    },
  ),
)

/** `prisma-schema`'s conventions. */
export const PrismaSchemaConventionsSchema = define(
  document,
  'prismaSchema',
  Closed(
    {fields: Type.Optional(fields('prismaSchemaFields', ['table', 'view', 'column', 'enum']))},
    {
      description:
        "`prisma-schema`'s conventions: data fields on tables, views, columns and enums from documentation tags. Prisma names tables and columns only with `@@map` and `@map`, so it reads no `naming`.",
    },
  ),
)

/** `go-orm-schema`'s conventions. */
export const GoOrmSchemaConventionsSchema = define(
  document,
  'goOrmSchema',
  Closed(
    {
      naming: Type.Optional(
        Closed(
          {tables: Type.Optional(NamingRuleSchema)},
          {
            description:
              "How xorm or GORM names the tables it derives (not those a `TableName()` names), such as GORM's `NamingStrategy{TablePrefix}`.",
          },
        ),
      ),
    },
    {description: "`go-orm-schema`'s conventions: how the ORM names the tables it derives. It applies `naming` to tables only."},
  ),
)

/**
 * The root of `conventions/v0.json`: a definition's `inputs.conventions`, each section by its name. Each built-in reads
 * the sections its model has (its `$defs` entry, such as `prismaSchema`), and a definition naming another fails to load.
 */
export const ConventionsSchema = define(
  document,
  undefined,
  Closed(
    {fields: Type.Optional(fields('fields')), naming: Type.Optional(NamingSchema)},
    {
      description:
        "A built-in extractor's conventions (`inputs.conventions`): data, as that built-in's own options, with no code and no `--trust`. Anything data can't say is a stage in the team's own language. Sections mean the same in every built-in that reads them; each built-in's own `$defs` entry lists the ones it reads.",
    },
  ),
)
