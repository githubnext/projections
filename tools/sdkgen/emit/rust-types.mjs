// The Rust SDK's typed `schema` module (packages/extractors/sdk/src/schema.rs), from the intermediate model: the
// protocol's messages as serde structs and, per domain schema, each kind's data as a record with a constructor that
// draws the item, beside the SDK's `Value` API, which it doesn't replace. Written as rustfmt writes it.
import {commented, header, pascal, snake} from '../contract.mjs'

/** Rust's reserved words, which a field takes as a raw identifier (`r#type`). */
const reserved = new Set([
  'abstract',
  'as',
  'async',
  'await',
  'become',
  'box',
  'break',
  'const',
  'continue',
  'do',
  'dyn',
  'else',
  'enum',
  'extern',
  'final',
  'fn',
  'for',
  'gen',
  'if',
  'impl',
  'in',
  'let',
  'loop',
  'macro',
  'match',
  'mod',
  'move',
  'mut',
  'override',
  'priv',
  'pub',
  'ref',
  'return',
  'static',
  'struct',
  'trait',
  'true',
  'try',
  'type',
  'typeof',
  'unsafe',
  'unsized',
  'use',
  'virtual',
  'where',
  'while',
  'yield',
])

/** A Rust identifier for a JSON field or kind: snake_case, raw when reserved. */
function identifier(name) {
  const plain = snake(name)
  return reserved.has(plain) ? `r#${plain}` : plain
}

/** A documentation comment, each line at `indent`. */
const documented = (description, indent) => (description ? commented(description, `${indent}/// `) : [])

/** A type's Rust spelling. */
function rustType(type) {
  switch (type.kind) {
    case 'string':
    case 'enum':
      return 'String'
    case 'boolean':
      return 'bool'
    case 'integer':
      return 'i64'
    case 'number':
      return 'f64'
    case 'json':
      return 'Value'
    case 'opaque':
      return 'Map<String, Value>'
    case 'array':
      return `Vec<${rustType(type.items)}>`
    case 'map':
      return type.values.kind === 'json' ? 'Map<String, Value>' : `BTreeMap<String, ${rustType(type.values)}>`
    case 'named':
      return type.name
    default:
      throw new Error(`Rust has no spelling for a ${type.kind}`)
  }
}

/**
 * A field's Rust type and serde attributes. One that may be absent is an `Option`, left out when `None`; one that may be
 * null too is an `Option<Option<_>>`, so absent, null and a value stay three states and are written back as they were
 * read; a required one that may be null is an `Option`, written as null when `None`.
 */
function spelled(field) {
  const rust = rustType(field.type)
  const attributes = [`rename = ${JSON.stringify(field.name)}`]
  if (field.required) return {type: field.type.nullable ? `Option<${rust}>` : rust, attributes}
  attributes.push('default', 'skip_serializing_if = "Option::is_none"')
  if (!field.type.nullable) return {type: `Option<${rust}>`, attributes}
  attributes.push('with = "crate::schema::nullable"')
  return {type: `Option<Option<${rust}>>`, attributes}
}

/** A named enum: its variants, each renamed to its JSON value. */
function enumeration(type, indent) {
  return [
    ...documented(type.description, indent),
    `${indent}#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]`,
    `${indent}pub enum ${type.name} {`,
    ...type.values.flatMap(value => [`${indent}    #[serde(rename = ${JSON.stringify(value)})]`, `${indent}    ${pascal(value)},`]),
    `${indent}}`,
  ]
}

/** The widest a function-like attribute's arguments are on one line: rustfmt's `attr_fn_like_width` at our width. */
const ATTRIBUTE_WIDTH = 98

/** `#[serde(…)]` as rustfmt writes it: on one line, or an argument a line when they're too wide. */
function serdeAttribute(attributes, indent) {
  const joined = attributes.join(', ')
  if (joined.length <= ATTRIBUTE_WIDTH) return [`${indent}#[serde(${joined})]`]
  return [
    `${indent}#[serde(`,
    ...attributes.map((attribute, index) => `${indent}    ${attribute}${index < attributes.length - 1 ? ',' : ''}`),
    `${indent})]`,
  ]
}

/** A named record: a struct whose fields keep their JSON names, and whose unknown fields an open record keeps. */
function record(type, indent) {
  const defaulted = type.fields.every(field => !field.required)
  const derives = ['Clone', 'Debug', ...(defaulted ? ['Default'] : []), 'PartialEq', 'Serialize', 'Deserialize']
  const lines = [...documented(type.description, indent), `${indent}#[derive(${derives.join(', ')})]`, `${indent}pub struct ${type.name} {`]
  for (const field of type.fields) {
    const {type: rust, attributes} = spelled(field)
    lines.push(
      ...documented(field.description, `${indent}    `),
      ...serdeAttribute(attributes, `${indent}    `),
      `${indent}    pub ${identifier(field.name)}: ${rust},`,
    )
  }
  if (type.open) {
    lines.push(
      `${indent}    /// Fields this release doesn't know, kept so that what is read is written back unchanged.`,
      `${indent}    #[serde(flatten)]`,
      `${indent}    pub unknown: Map<String, Value>,`,
    )
  }
  lines.push(`${indent}}`)
  return lines
}

/** Every named type of a model, records and enums, each followed by a blank line. */
function declarations(model, indent) {
  return [...model.types.values()].flatMap(type => [...(type.kind === 'enum' ? enumeration(type, indent) : record(type, indent)), ''])
}

/** A domain kind's constructor: the item of that kind, its `data` the record. */
function constructor({collection, kind, data}, indent) {
  const name = identifier(kind)
  const entity = collection === 'entities'
  const parameters = entity ? 'id: &str, label: &str' : 'id: &str, from: &str, to: &str'
  const ends = entity ? ['label: label.to_owned(),'] : ['from: from.to_owned(),', 'to: to.to_owned(),', 'label: None,']
  const item = entity ? 'super::Entity' : 'super::Relationship'
  return [
    `${indent}/// A \`${kind}\` ${entity ? 'entity' : 'relationship'}, its \`data\` the record given.`,
    `${indent}pub fn ${name}(${parameters}, data: &${data}) -> ${item} {`,
    `${indent}    ${item} {`,
    `${indent}        id: id.to_owned(),`,
    `${indent}        kind: ${JSON.stringify(kind)}.to_owned(),`,
    ...ends.map(line => `${indent}        ${line}`),
    `${indent}        label_format: None,`,
    `${indent}        label_parts: None,`,
    `${indent}        data: Some(data_of(data)),`,
    `${indent}        previous_ids: None,`,
    `${indent}        evidence: None,`,
    `${indent}        confidence: None,`,
    `${indent}        unrecorded: None,`,
    `${indent}    }`,
    `${indent}}`,
    '',
  ]
}

/**
 * The module: the protocol's types, then a module per domain schema that refines kinds (`schema::database`), each with
 * its kinds' records and constructors.
 */
export function rustTypes(protocol, domains) {
  const lines = [
    `// ${header.replace('contract.json', 'contract.json and the published schemas')}`,
    '//! The protocol and its domain schemas as types, beside the [`Value`] API, generated from the published JSON',
    '//! Schemas: the request and an extraction (`Request`, `Extraction`, `Entity`, …), and per domain schema each',
    "//! kind's `data` with a constructor that draws the item (`schema::database::column`). Unknown fields are kept,",
    '//! so a document read and written back is unchanged.',
    '',
    'use serde::{Deserialize, Serialize};',
    'use serde_json::{Map, Value};',
    ...(usesBTreeMap(protocol, domains) ? ['use std::collections::BTreeMap;'] : []),
    '',
    ...declarations(protocol, ''),
    "/// A field that may be absent or null: `None` when absent, `Some(None)` when null, so it's written back as it was read.",
    'pub(crate) mod nullable {',
    '    use serde::{Deserialize, Deserializer, Serialize, Serializer};',
    '',
    "    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Option<T>>, D::Error> {",
    '        Option::<T>::deserialize(deserializer).map(Some)',
    '    }',
    '',
    '    pub fn serialize<T: Serialize, S: Serializer>(value: &Option<Option<T>>, serializer: S) -> Result<S::Ok, S::Error> {',
    '        match value {',
    '            Some(inner) => inner.serialize(serializer),',
    '            None => serializer.serialize_none(),',
    '        }',
    '    }',
    '}',
    '',
  ]
  for (const {document, model, kinds} of domains) {
    const module = identifier(document.replace(/\/v0\.json$/u, ''))
    lines.push(
      `/// \`${document.replace(/\.json$/u, '')}\`'s kinds and what their \`data\` holds.`,
      `pub mod ${module} {`,
      '    use serde::{Deserialize, Serialize};',
      '    use serde_json::{Map, Value};',
      '',
      ...declarations(withDocumentedData(model, kinds), '    '),
      ...kinds.flatMap(({collection, kinds: names, data}) => names.flatMap(kind => constructor({collection, kind, data}, '    '))),
      "    /// A record as an item's `data`.",
      '    fn data_of(data: &impl Serialize) -> Map<String, Value> {',
      '        match serde_json::to_value(data) {',
      '            Ok(Value::Object(object)) => object,',
      '            _ => Map::new(),',
      '        }',
      '    }',
      '}',
      '',
    )
  }
  return {'packages/extractors/sdk/src/schema.rs': lines.slice(0, lines.at(-1) === '' ? -1 : undefined).concat([''])}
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

function usesBTreeMap(protocol, domains) {
  const spells = model =>
    [...model.types.values()].some(type => type.kind === 'record' && type.fields.some(field => rustType(field.type).includes('BTreeMap')))
  return spells(protocol) || domains.some(({model}) => spells(model))
}
