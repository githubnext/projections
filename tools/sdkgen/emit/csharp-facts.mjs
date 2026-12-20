// The .NET extractors' facts types (docs/contracts/facts.md), their private format, `internal` source each of them
// compiles in: the envelope, `FactsDocument`, whose facts stay JSON objects, and, per extractor, a class for each kind
// it reads, deriving from the hand-written `Fact`, with the kinds its reader types (`EfCoreFacts.Kinds`). Written as
// `dotnet format` writes it, which CI's .NET job holds it to.
import {capitalized, pascal} from '../contract.mjs'
import {declarations, generatedFile, property, summary} from './csharp-types.mjs'
import {dotnetFactsDirectory, dotnetFactsSchemas} from '../selection.mjs'

/** The namespace of the .NET extractors' shared internal source, which the facts types are part of. */
const namespace = 'GitHubNext.Projections.Extractors.Dotnet'

/** What the facts types are generated from, in their header. */
const from = `${dotnetFactsSchemas}/`

/** Words a kind's namespace is written with in C#, where capitalizing it isn't how .NET writes it. */
const spelled = new Map([['efcore', 'EfCore']])

/** A kind's class name: `efcore.entity` is `EfCoreEntity`, `source.location` `SourceLocation`. */
export const kindClass = kind =>
  kind
    .split(/[.-]/u)
    .map(word => spelled.get(word) ?? capitalized(word))
    .join('')

/**
 * Each extractor's kinds: the class holding them, in a file of its name, and the kinds its reader also types
 * (`shared`, the kinds every extractor reads).
 */
const libraries = {
  shared: {holder: 'SharedFacts', description: 'The fact kinds every .NET extractor reads.'},
  dotnetServices: {holder: 'DiFacts', description: 'The fact kinds `dotnet-di` reads: `di.` and the shared kinds.', with: 'SharedFacts'},
  efCore: {
    holder: 'EfCoreFacts',
    description: 'The fact kinds `efcore-schema` reads: `efcore.` and the shared kinds.',
    with: 'SharedFacts',
  },
  publicApi: {
    holder: 'ApiFacts',
    description: 'The fact kinds `dotnet-public-api` reads: `api.` and the shared kinds.',
    with: 'SharedFacts',
  },
}

/** The checks a field's schema asks for beyond its type, by keyword: `Fact`'s helper and the value it takes. */
const checks = [
  ['minLength', 'CheckMinLength', String],
  ['maxLength', 'CheckMaxLength', String],
  ['pattern', 'CheckPattern', JSON.stringify],
  ['minimum', 'CheckMinimum', String],
  ['maximum', 'CheckMaximum', String],
  ['enum', 'CheckEnum', values => enumValues(values)],
]

/** An enum's values as C# string literals: the model types every enum as a string, so each value must be one. */
function enumValues(values) {
  if (!values.every(value => typeof value === 'string')) throw new Error(`An enum of ${JSON.stringify(values)} isn't one of strings`)
  return values.map(value => JSON.stringify(value)).join(', ')
}

/** The schema at `node`, its `$ref` followed, and the document it is in (`#/$defs/id` in the kind's own, or another's). */
function resolved(node, document, schemaAt) {
  if (!node.$ref) return {node, document}
  const [target, pointer = ''] = node.$ref.startsWith('#') ? [document, node.$ref.slice(1)] : node.$ref.split('#')
  const found = pointer
    .split('/')
    .slice(1)
    .reduce((at, part) => at?.[part], schemaAt(target))
  if (!found) throw new Error(`${document}: ${node.$ref} names nothing`)
  const inner = resolved(found, target, schemaAt)
  return {node: {...inner.node, ...Object.fromEntries(Object.entries(node).filter(([key]) => key !== '$ref'))}, document: inner.document}
}

/** A C# string for the field path `path`, interpolated when it names an index or a key. */
const pathLiteral = path => (path.includes('{') ? `$${JSON.stringify(path)}` : JSON.stringify(path))

/** The deepest records, lists and maps a kind's checks follow: past it a schema is cyclic, which sdkgen doesn't map. */
const MAX_DEPTH = 8

/** The C# expression for `field` of the record `value`: a `Maybe<T>` (absent or null) by its value, null unless present. */
const member = (value, field) =>
  `${value}.${pascal(field.name)}${!field.required && field.type.nullable && field.type.kind !== 'json' ? '.Value' : ''}`

/**
 * The check that a list's item or a map's value, `expression`, isn't null, unless its type allows null. Reading checks
 * an object's null fields itself (`FactJson`), but not the items and values of its collections.
 */
const presence = (type, expression, path, indent) =>
  type.nullable || type.kind === 'json' ? [] : [`${indent}CheckPresent(${pathLiteral(path)}, ${expression});`]

/** The JSON types a JSON-kept record's field is checked for, by its schema's `type`. */
const jsonTypes = new Set(['string', 'boolean', 'array', 'object'])

/** Whether a schema allows JSON's null: its `type` names `null`. */
const allowsNull = schema => [schema.type].flat().includes('null')

/**
 * The checks of the JSON object `expression` (a record the model keeps as JSON): each field its schema requires is
 * there, and each of its own fields, its schema's `$ref` followed, isn't null unless that allows it and has its string
 * enum's values, its simple type and its string's minimum length. Fields deeper in it are left to the schema of whatever
 * holds it when drawn.
 */
function jsonRecordChecks(schema, document, schemaAt, expression, path, indent) {
  const lines = schema.required?.length
    ? [`${indent}CheckRequired(${pathLiteral(path)}, ${expression}, ${schema.required.map(name => JSON.stringify(name)).join(', ')});`]
    : []
  for (const [name, node] of Object.entries(schema.properties ?? {})) {
    const field = resolved(node, document, schemaAt).node
    const at = pathLiteral(`${path}.${name}`)
    const value = `${expression}?[${JSON.stringify(name)}]`
    if (!allowsNull(field)) lines.push(`${indent}CheckJsonNotNull(${at}, ${expression}, ${JSON.stringify(name)});`)
    if (Array.isArray(field.enum)) lines.push(`${indent}CheckJsonEnum(${at}, ${value}, ${enumValues(field.enum)});`)
    else if (jsonTypes.has(field.type)) lines.push(`${indent}CheckJsonType(${at}, ${value}, ${JSON.stringify(field.type)});`)
    if (field.minLength !== undefined) {
      lines.push(`${indent}CheckMinLength(${at}, (${value} as JsonValue)?.GetValue<string>(), ${field.minLength});`)
    }
  }
  return lines
}

/**
 * The checks of the value `expression` (C#), of the model's `type` and the schema `node`, at the field path `path`: a
 * line per constraint on it beyond its type and, through a record's fields, a list's items and a map's values, each one
 * nested in it. A value that may be absent or null is checked once it is there; one the model keeps as JSON isn't
 * typed, so nothing in it is. `names` numbers the variables, which C# scopes to the whole method.
 */
function valueChecks(type, node, document, context, expression, path, indent, depth) {
  const {schemaAt, types, names} = context
  if (depth > MAX_DEPTH) throw new Error(`${document}: ${path} nests deeper than ${MAX_DEPTH}, which sdkgen doesn't map`)
  const {node: resolvedNode, document: at} = resolved(node, document, schemaAt)
  const branches = (resolvedNode.anyOf ?? resolvedNode.oneOf ?? []).filter(branch => branch.type !== 'null')
  const schema = branches.length === 1 ? resolved(branches[0], at, schemaAt).node : resolvedNode
  // A named enum is a string, checked as one; a named record's checks are its fields'.
  const named = type.kind === 'named' ? types.get(type.name) : undefined
  const record = named?.kind === 'enum' ? undefined : named
  // A record the model keeps as JSON (a domain schema's, which the drawn item's data holds as it is) is checked at its
  // own level (`jsonRecordChecks`); anything else JSON is unchecked.
  if (type.kind === 'opaque') return jsonRecordChecks(schema, at, schemaAt, expression, path, indent)
  if (type.kind === 'json' || (type.kind === 'map' && type.values.kind === 'json')) return []
  const lines = record
    ? []
    : checks
        .filter(([keyword]) => schema[keyword] !== undefined)
        .map(([keyword, helper, literal]) => `${indent}${helper}(${pathLiteral(path)}, ${expression}, ${literal(schema[keyword])});`)
  const nests = Boolean(record?.fields) || type.kind === 'array' || type.kind === 'map'
  const value = nests ? `value${names.next++}` : ''
  const deeper = `${indent}    `
  const within = inner => (inner.length ? [`${indent}if (${expression} is { } ${value})`, `${indent}{`, ...inner, `${indent}}`] : [])
  if (record?.fields) {
    const properties = schema.properties ?? {}
    lines.push(
      ...within(
        record.fields
          .filter(field => properties[field.name])
          .flatMap(field =>
            valueChecks(field.type, properties[field.name], at, context, member(value, field), `${path}.${field.name}`, deeper, depth + 1),
          ),
      ),
    )
  } else if (type.kind === 'array') {
    const [item, index] = [`item${names.next}`, `index${names.next++}`]
    const itemPath = `${path}[{${index}}]`
    const inner = [
      ...presence(type.items, item, itemPath, `${deeper}    `),
      ...valueChecks(type.items, schema.items ?? {}, at, context, item, itemPath, `${deeper}    `, depth + 1),
    ]
    if (inner.length) {
      lines.push(
        ...within([
          `${deeper}foreach (var (${item}, ${index}) in ${value}.Select((each, at) => (each, at)))`,
          `${deeper}{`,
          ...inner,
          `${deeper}}`,
        ]),
      )
    }
  } else if (type.kind === 'map') {
    const [key, entry] = [`key${names.next}`, `entry${names.next++}`]
    const entryPath = `${path}[{${key}}]`
    const inner = [
      ...presence(type.values, entry, entryPath, `${deeper}    `),
      ...valueChecks(type.values, schema.additionalProperties ?? {}, at, context, entry, entryPath, `${deeper}    `, depth + 1),
    ]
    if (inner.length) {
      lines.push(...within([`${deeper}foreach (var (${key}, ${entry}) in ${value})`, `${deeper}{`, ...inner, `${deeper}}`]))
    }
  }
  return lines
}

/** The `Check()` of a kind's fields: a line per constraint its schema puts on a field beyond its type, nested ones too. */
function checkLines(type, schema, schemaAt, types) {
  const context = {schemaAt, types, names: {next: 0}}
  const properties = schema.properties ?? {}
  return type.fields
    .filter(field => field.name !== 'kind' && field.name !== 'id' && properties[field.name])
    .flatMap(field =>
      valueChecks(
        field.type,
        properties[field.name],
        schema.$id,
        context,
        member('this', field).replace(/^this\./u, ''),
        field.name,
        '        ',
        0,
      ),
    )
}

/** A kind's class: its fields beside `kind` and `id`, which `Fact` holds with the fields this release doesn't know. */
function kindDeclaration(kind, type, schema, schemaAt, types) {
  const name = kindClass(kind)
  const lines = [
    ...summary(type.description ?? `A \`${kind}\` fact.`, ''),
    `internal sealed class ${name} : Fact`,
    '{',
    ...summary(`The kind, \`${kind}\`.`, '    '),
    `    public const string KindName = ${JSON.stringify(kind)};`,
    '',
    ...summary(`A \`${kind}\` fact.`, '    '),
    `    public ${name}()`,
    '        : base(KindName)',
    '    {',
    '    }',
  ]
  for (const field of type.fields) {
    if (field.name === 'kind' || field.name === 'id') continue
    const property_ = pascal(field.name)
    if (['Kind', 'Id', 'Unknown', 'KindName', name].includes(property_)) {
      throw new Error(`${kind}.${field.name} would be named ${property_}, which a fact's class can't declare`)
    }
    const {type: spelledType, modifiers, attributes} = property(field, new Set())
    lines.push(
      '',
      ...summary(field.description ?? `The \`${field.name}\` field.`, '    '),
      `    [JsonPropertyName(${JSON.stringify(field.name)})]`,
      ...attributes.map(attribute => `    ${attribute}`),
      `    public ${modifiers}${spelledType} ${property_} { get; set; }`,
    )
  }
  const constraints = checkLines(type, schema, schemaAt, types)
  if (constraints.length) {
    lines.push(
      '',
      ...summary("Checks the fact's fields against the constraints of its kind's schema.", '    '),
      '    protected internal override void Check()',
      '    {',
      '        base.Check();',
      ...constraints,
      '    }',
    )
  }
  lines.push('}')
  return {lines, requiresId: type.fields.some(field => field.name === 'id' && field.required)}
}

/** An extractor's file: the records its kinds hold, its kinds' classes, and the kinds its reader types. */
function libraryFile(library, kinds, schemas, model, schemaAt) {
  const {holder, description, with: shared} = libraries[library]
  for (const kind of kinds) {
    const named = schemas(kind)?.properties?.kind?.const
    if (named !== kind) {
      throw new Error(`The schema of ${kind} names its kind ${JSON.stringify(named)}; the reader and the helper would write ${kind}`)
    }
  }
  const declared = kinds.map(kind => ({
    kind,
    ...kindDeclaration(kind, model.types.get(kindClass(kind)), schemas(kind), schemaAt, model.types),
  }))
  const registered = declared.map(
    ({kind, requiresId}) => `.With<${kindClass(kind)}>(${kindClass(kind)}.KindName, requiresId: ${requiresId})`,
  )
  // The records an extractor's kinds hold (an attribute, a parameter), besides the kinds themselves.
  const names = new Set(kinds.map(kindClass))
  const records = {types: new Map([...model.types].filter(([name]) => !names.has(name)))}
  return generatedFile(
    namespace,
    [
      ...(records.types.size ? [...declarations(records, '', 'internal'), ''] : []),
      ...declared.flatMap(({lines}) => [...lines, '']),
      ...summary(description, ''),
      `internal static class ${holder}`,
      '{',
      ...summary('The kinds a reader types; it reads every other kind as an `UnknownFact`.', '    '),
      `    public static FactKinds Kinds { get; } = ${shared ? `${shared}.Kinds` : 'FactKinds.Empty'}`,
      ...registered.map((line, index) => `        ${line}${index === registered.length - 1 ? ';' : ''}`),
      '}',
    ],
    from,
  )
}

/** The envelope's file, and each extractor's: `models` holds each extractor's model of the kinds it reads. */
export function csharpFacts(envelope, models, factKinds, schemaOf, schemaAt) {
  return {
    [`${dotnetFactsDirectory}/FactsDocument.cs`]: generatedFile(namespace, declarations(envelope, '', 'internal'), from),
    ...Object.fromEntries(
      Object.entries(factKinds).map(([library, kinds]) => [
        `${dotnetFactsDirectory}/${libraries[library].holder}.cs`,
        libraryFile(library, kinds, schemaOf, models[library], schemaAt),
      ]),
    ),
  }
}
