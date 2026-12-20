// The .NET SDK's protocol and domain types (packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Schema),
// from the intermediate model: the protocol's messages as classes System.Text.Json reads and writes, and per domain
// schema each kind's data as a class with a factory that draws the item (`Database.Column(id, label, data)`). Decoding
// is lenient: a field typed by an enum is a string, with the enum's values as constants, and an open record keeps the
// fields it doesn't know, so a newer runner's request is read and a document is written back unchanged. Written as
// `dotnet format` writes it, which CI's .NET job holds it to.
import {commented, header, pascal} from '../contract.mjs'

export const root = 'packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Schema'
export const namespace = 'GitHubNext.Projections.Extractor'

/** The name of the property an open record keeps unknown fields in. */
const UNKNOWN = 'Unknown'

/** Text as XML documentation: `<`, `>` and `&` escaped, and Markdown's `code` as `<c>code</c>`. */
const xml = text =>
  text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll(/\x60([^\x60]+)\x60/gu, '<c>$1</c>')

/** A `<summary>` comment at `indent`, wrapped as the repository's comments are. */
export const summary = (text, indent) => [`${indent}/// <summary>`, ...commented(xml(text), `${indent}/// `), `${indent}/// </summary>`]

/** A type's C# spelling, without the `?` an absent field adds: a named enum is a string, as every enum is. */
export function csharpType(type, enums) {
  switch (type.kind) {
    case 'string':
    case 'enum':
      return 'string'
    case 'boolean':
      return 'bool'
    case 'integer':
      return 'long'
    case 'number':
      return 'double'
    case 'json':
      return 'JsonNode'
    case 'opaque':
      return 'JsonObject'
    case 'array':
      return `List<${csharpType(type.items, enums)}>`
    case 'map':
      return type.values.kind === 'json' ? 'JsonObject' : `Dictionary<string, ${csharpType(type.values, enums)}>`
    case 'named':
      return enums.has(type.name) ? 'string' : type.name
    default:
      throw new Error(`C# has no spelling for a ${type.kind}`)
  }
}

/** Whether a type is a JSON value, which may itself be JSON's null: `JsonNode` is null then. */
const isJson = type => type.kind === 'json'

/**
 * A field's property: its type, and the attributes that keep absent and null apart. A required field is `required`; one
 * that may be absent is nullable and left out when null; one that may be absent or null is a `Maybe<T>`, left out
 * when absent and written as null when null, so it's written back as it was read.
 */
export function property(field, enums) {
  const type = csharpType(field.type, enums)
  if (field.required) {
    const nullable = field.type.nullable || isJson(field.type)
    return {type: nullable ? `${type}?` : type, modifiers: 'required ', attributes: []}
  }
  if (field.type.nullable && !isJson(field.type)) {
    return {type: `Maybe<${type}?>`, modifiers: '', attributes: ['[JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingDefault)]']}
  }
  return {type: `${type}?`, modifiers: '', attributes: ['[JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]']}
}

/** A record's description, or what it holds when the schema doesn't say. */
const describe = (type, fallback) => type.description ?? fallback

/** A named record: a class whose properties keep their JSON names, and whose unknown fields an open record keeps. */
function record(type, indent, enums, access) {
  const lines = [
    ...summary(describe(type, `The ${type.name} record.`), indent),
    `${indent}${access} sealed partial class ${type.name}`,
    `${indent}{`,
  ]
  for (const field of type.fields) {
    const name = pascal(field.name)
    if (name === type.name || name === UNKNOWN) throw new Error(`${type.name}.${field.name} would be named ${name}, which C# can't declare`)
    const {type: spelled, modifiers, attributes} = property(field, enums)
    lines.push(
      ...summary(field.description ?? `The \`${field.name}\` field.`, `${indent}    `),
      `${indent}    [JsonPropertyName(${JSON.stringify(field.name)})]`,
      ...attributes.map(attribute => `${indent}    ${attribute}`),
      `${indent}    public ${modifiers}${spelled} ${name} { get; set; }`,
      '',
    )
  }
  if (type.open) {
    lines.push(
      ...summary("Fields this release doesn't know, kept so that what is read is written back unchanged.", `${indent}    `),
      `${indent}    [JsonExtensionData]`,
      `${indent}    public Dictionary<string, JsonElement>? ${UNKNOWN} { get; set; }`,
      '',
    )
  }
  if (lines.at(-1) === '') lines.pop()
  lines.push(`${indent}}`)
  return lines
}

/** A named enum: the values a string field takes, as constants. */
function enumeration(type, indent, access) {
  const lines = [
    ...summary(describe(type, `The values of ${type.name}.`), indent),
    `${indent}${access} static class ${type.name}`,
    `${indent}{`,
  ]
  for (const value of type.values) {
    lines.push(
      ...summary(`\`${value}\`.`, `${indent}    `),
      `${indent}    public const string ${pascal(value)} = ${JSON.stringify(value)};`,
      '',
    )
  }
  lines.pop()
  lines.push(`${indent}}`)
  return lines
}

/** Every named type of a model, records and enums, a blank line between each, each `access` (`public`, `internal`). */
export function declarations(model, indent, access = 'public') {
  const enums = new Set([...model.types.values()].filter(type => type.kind === 'enum').map(type => type.name))
  return [...model.types.values()].flatMap((type, index) => [
    ...(index ? [''] : []),
    ...(type.kind === 'enum' ? enumeration(type, indent, access) : record(type, indent, enums, access)),
  ])
}

/** Each namespace a generated file may use, and what in its body uses it. */
const namespaces = [
  ['System.Diagnostics.CodeAnalysis', /\[Experimental\(/u],
  ['System.Text.Json', /\bJsonElement\b/u],
  ['System.Text.Json.Nodes', /\bJson(?:Node|Object|Array)\b/u],
  ['System.Text.Json.Serialization', /\[Json[A-Z]\w*[(\]]/u],
]

/** The `using` directives `body`'s lines need, and no others, which the build would reject as unnecessary. */
export function usingsFor(body) {
  const text = body.join('\n')
  return namespaces.filter(([, uses]) => uses.test(text)).map(([name]) => `using ${name};`)
}

/** A domain kind's factory: the item of that kind, its `data` the record. */
function factory({collection, kind, data}, indent) {
  const entity = collection === 'entities'
  const parameters = entity ? 'string id, string label' : 'string id, string from, string to'
  const item = entity ? 'Entity' : 'Relationship'
  const ends = entity ? ['Label = label,'] : ['From = from,', 'To = to,']
  return [
    ...summary(`A \`${kind}\` ${entity ? 'entity' : 'relationship'}, its \`data\` the record given.`, indent),
    `${indent}public static ${item} ${pascal(kind)}(${parameters}, ${data} data) => new()`,
    `${indent}{`,
    `${indent}    Id = id,`,
    `${indent}    Kind = ${JSON.stringify(kind)},`,
    ...ends.map(line => `${indent}    ${line}`),
    `${indent}    Data = DomainData.Of(data),`,
    `${indent}};`,
  ]
}

/** A model whose data records say which kinds hold them, when the schema doesn't describe them itself. */
function withDocumentedData(model, kinds) {
  const holders = new Map(kinds.map(({collection, kinds: names, data}) => [data, {collection, names}]))
  const types = new Map(
    [...model.types].map(([name, type]) => {
      const holder = holders.get(name)
      if (type.description || !holder) return [name, type]
      const item = holder.collection === 'entities' ? 'an entity' : 'a relationship'
      const named = holder.names.map(kind => `\`${kind}\``).join(', ')
      return [name, {...type, description: `What ${item}'s \`data\` holds when its kind is ${named}.`}]
    }),
  )
  return {types}
}

/** The file of one domain schema: a static class holding its kinds' records and factories. */
function domainFile({document, model, kinds}) {
  const name = pascal(document.replace(/\/v0\.json$/u, ''))
  const factories = kinds.flatMap(({collection, kinds: names, data}) => names.map(kind => ({collection, kind, data})))
  for (const {kind} of factories) {
    if (model.types.has(pascal(kind))) throw new Error(`${document}'s kind ${kind} and a record would both be named ${pascal(kind)}`)
  }
  return generatedFile(`${namespace}.Domains`, [
    ...summary(`\`${document.replace(/\.json$/u, '')}\`'s kinds, what their \`data\` holds, and a factory per kind.`, ''),
    `public static class ${name}`,
    '{',
    ...declarations(withDocumentedData(model, kinds), '    '),
    ...factories.flatMap(entry => ['', ...factory(entry, '    ')]),
    '}',
  ])
}

/** A generated file: the header (naming what it's generated from), the usings its body needs, its namespace and its body. */
export function generatedFile(space, body, from = 'packages/schemas/fixtures/sdk/contract.json and the published schemas') {
  return [
    `// ${header.replace('packages/schemas/fixtures/sdk/contract.json', from)}`,
    ...usingsFor(body),
    '',
    `namespace ${space};`,
    '',
    ...body,
    '',
  ]
}

/** The protocol's types in one file, and a file per domain schema that refines kinds. */
export function csharpTypes(protocol, domains) {
  return {
    [`${root}/Protocol.cs`]: generatedFile(namespace, declarations(protocol, '')),
    ...Object.fromEntries(
      domains.map(domain => [`${root}/Domains/${pascal(domain.document.replace(/\/v0\.json$/u, ''))}.cs`, domainFile(domain)]),
    ),
  }
}
