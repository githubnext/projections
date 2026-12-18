// The .NET SDK's facts types (docs/contracts/facts.md): the envelope, `FactsDocument`, whose facts stay JSON objects,
// and, per library, a class for each kind it reads, deriving from the hand-written `Fact`, with the kinds a reader
// types (`SharedFacts.Kinds`). A kind whose schema says it is experimental is `[Experimental]`, so code that reads it
// says so. Written as `dotnet format` writes it, which CI's .NET job holds it to.
import {capitalized, pascal} from '../contract.mjs'
import {declarations, generatedFile, namespace, property, root, summary} from './csharp-types.mjs'

/** Words a kind's namespace is written with in C#, where capitalizing it isn't how .NET writes it. */
const spelled = new Map([['efcore', 'EfCore']])

/** A kind's class name: `efcore.entity` is `EfCoreEntity`, `source.location` `SourceLocation`. */
export const kindClass = kind =>
  kind
    .split(/[.-]/u)
    .map(word => spelled.get(word) ?? capitalized(word))
    .join('')

/** The diagnostic code an experimental kind's `[Experimental]` reports. */
const EXPERIMENTAL = 'PROJECTIONS0001'

/** The libraries' directory, beside the SDK's core. */
const sdk = 'packages/extractors/sdk-dotnet'

/**
 * Each library's classes: its directory, namespace and the class holding its kinds, and the library whose kinds its
 * reader also types (`shared`, the kinds every library reads).
 */
const libraries = {
  shared: {directory: root, namespace, holder: 'SharedFacts', description: 'The fact kinds every library reads.'},
  dotnetServices: {
    directory: `${sdk}/GitHubNext.Projections.Extractors.DotnetServices`,
    namespace: 'GitHubNext.Projections.Extractors.DotnetServices',
    holder: 'DotnetServicesFacts',
    description: 'The fact kinds the dependency injection library reads: `di.` and the shared kinds.',
    with: 'SharedFacts',
  },
  efCore: {
    directory: `${sdk}/GitHubNext.Projections.Extractors.EfCore`,
    namespace: 'GitHubNext.Projections.Extractors.EfCore',
    holder: 'EfCoreFacts',
    description: 'The fact kinds the EF Core library reads: `efcore.` and the shared kinds.',
    with: 'SharedFacts',
  },
  publicApi: {
    directory: `${sdk}/GitHubNext.Projections.Extractors.PublicApi`,
    namespace: 'GitHubNext.Projections.Extractors.PublicApi',
    holder: 'PublicApiFacts',
    description: 'The fact kinds the public API library reads: `api.` and the shared kinds.',
    with: 'SharedFacts',
  },
}

/** The library each kind's class is generated in. */
export const factLibraries = libraries

/** The checks a field's schema asks for beyond its type, by keyword: `Fact`'s helper and the value it takes. */
const checks = [
  ['minLength', 'CheckMinLength', String],
  ['maxLength', 'CheckMaxLength', String],
  ['pattern', 'CheckPattern', JSON.stringify],
  ['minimum', 'CheckMinimum', String],
  ['maximum', 'CheckMaximum', String],
]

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
  const record = type.kind === 'named' ? types.get(type.name) : undefined
  if (type.kind === 'json' || type.kind === 'opaque' || (type.kind === 'map' && type.values.kind === 'json')) return []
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
    const inner = valueChecks(type.items, schema.items ?? {}, at, context, item, `${path}[{${index}}]`, `${deeper}    `, depth + 1)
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
    const inner = valueChecks(
      type.values,
      schema.additionalProperties ?? {},
      at,
      context,
      entry,
      `${path}[{${key}}]`,
      `${deeper}    `,
      depth + 1,
    )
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
function kindDeclaration(kind, type, schema, schemaAt, inCore, types) {
  const name = kindClass(kind)
  const experimental = schema.stability === 'experimental'
  const lines = [
    ...summary(
      `${type.description ?? `A \`${kind}\` fact.`}${experimental ? ' Experimental: it may change or go in any release.' : ''}`,
      '',
    ),
    ...(experimental
      ? [
          `[Experimental(${JSON.stringify(EXPERIMENTAL)}, UrlFormat = "https://github.com/githubnext/projections/blob/main/docs/contracts/facts.md#experimental-kinds")]`,
        ]
      : []),
    `public sealed class ${name} : Fact`,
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
      // Overridden from another assembly, `protected internal` is `protected`.
      `    ${inCore ? 'protected internal' : 'protected'} override void Check()`,
      '    {',
      '        base.Check();',
      ...constraints,
      '    }',
    )
  }
  lines.push('}')
  return {lines, experimental, requiresId: type.fields.some(field => field.name === 'id' && field.required)}
}

/** A library's file: its kinds' classes, and the kinds its reader types. */
function libraryFile(library, kinds, schemas, model, schemaAt) {
  const {namespace: space, holder, description, with: shared} = libraries[library]
  const declared = kinds.map(kind => ({
    kind,
    ...kindDeclaration(kind, model.types.get(kindClass(kind)), schemas(kind), schemaAt, !shared, model.types),
  }))
  const anyExperimental = declared.some(({experimental}) => experimental)
  const registered = declared.map(
    ({kind, requiresId}) => `.With<${kindClass(kind)}>(${kindClass(kind)}.KindName, requiresId: ${requiresId})`,
  )
  // The records a library's kinds hold (an attribute, a parameter), besides the kinds themselves.
  const names = new Set(kinds.map(kindClass))
  const records = {types: new Map([...model.types].filter(([name]) => !names.has(name)))}
  return generatedFile(space, [
    ...(records.types.size ? [...declarations(records, ''), ''] : []),
    ...declared.flatMap(({lines}) => [...lines, '']),
    ...summary(description, ''),
    `public static class ${holder}`,
    '{',
    ...summary('The kinds a reader types; it reads every other kind as an `UnknownFact`.', '    '),
    ...(anyExperimental ? [`#pragma warning disable ${EXPERIMENTAL} // The registry names experimental kinds too.`] : []),
    `    public static FactKinds Kinds { get; } = ${shared ? `${shared}.Kinds` : 'FactKinds.Empty'}`,
    ...registered.map((line, index) => `        ${line}${index === registered.length - 1 ? ';' : ''}`),
    ...(anyExperimental ? [`#pragma warning restore ${EXPERIMENTAL}`] : []),
    '}',
  ])
}

/** The envelope's file, and each library's: `models` holds each library's model of the kinds it reads. */
export function csharpFacts(envelope, models, factKinds, schemaOf, schemaAt) {
  return {
    [`${root}/Facts.cs`]: generatedFile(namespace, declarations(envelope, '')),
    ...Object.fromEntries(
      Object.entries(factKinds).map(([library, kinds]) => [
        `${libraries[library].directory}/${libraries[library].holder}.cs`,
        libraryFile(library, kinds, schemaOf, models[library], schemaAt),
      ]),
    ),
  }
}
