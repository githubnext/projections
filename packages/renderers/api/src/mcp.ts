// An MCP server's surface, as the mcp-server extractor writes it in api/v0: its tools, prompts, resources and resource
// templates, each with the estimated tokens of its definition, its inputs (a tool's), arguments (a prompt's) or
// variables (a template's) as contract parameters, and its documentation.
import type {Entity} from '@githubnext/projections-schemas'
import type {ChangeClassification, ComparisonModel, SummaryNoun} from '@githubnext/projections-renderer-kit'
import type {SubjectIconName} from '@githubnext/projections-renderer-sdk/protocol'

/** The kinds of declaration an MCP server lists, in the order the view's sections show them. */
export const mcpKinds = ['tool', 'prompt', 'resource', 'resource-template'] as const
export type McpKind = (typeof mcpKinds)[number]

/** What `metadata.ecosystem` says of an MCP server's extraction. */
export const mcpEcosystem = 'mcp'

/** One section of the surface: what it holds, the words for its rows and their parameters, and its subject. */
export interface McpSection {
  kind: McpKind
  title: string
  /** The heading of its first column, and the table's accessible name for one row. */
  heading: string
  /** The heading of its parameters' column, for a kind called with parameters by name. */
  parameters?: string
  /** The heading of its address's column (`data.uri` or `data.uriTemplate`), for a resource or template. */
  address?: {label: string; field: 'uri' | 'uriTemplate'}
  icon: SubjectIconName
  noun: SummaryNoun
}

export const mcpSections: Record<McpKind, McpSection> = {
  tool: {kind: 'tool', title: 'Tools', heading: 'Tool', parameters: 'Inputs', icon: 'command', noun: {singular: 'tool', plural: 'tools'}},
  prompt: {
    kind: 'prompt',
    title: 'Prompts',
    heading: 'Prompt',
    parameters: 'Arguments',
    icon: 'page',
    noun: {singular: 'prompt', plural: 'prompts'},
  },
  resource: {
    kind: 'resource',
    title: 'Resources',
    heading: 'Resource',
    address: {label: 'URI', field: 'uri'},
    icon: 'file',
    noun: {singular: 'resource', plural: 'resources'},
  },
  'resource-template': {
    kind: 'resource-template',
    title: 'Resource templates',
    heading: 'Template',
    address: {label: 'URI template', field: 'uriTemplate'},
    icon: 'schema',
    noun: {singular: 'resource template', plural: 'resource templates'},
  },
}

const isMcpKind = (kind: string): kind is McpKind => (mcpKinds as readonly string[]).includes(kind)

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** Whether an extraction is an MCP server's: its metadata says so. */
function declaresMcp(extraction: {metadata?: unknown}): boolean {
  return isRecord(extraction.metadata) && extraction.metadata.ecosystem === mcpEcosystem
}

/**
 * Whether the view presents an MCP server's surface: either revision's metadata says it is one, or every declaration
 * of both is a tool, prompt, resource or resource template.
 */
export function isMcpSurface(model: Pick<ComparisonModel, 'before' | 'after'>): boolean {
  if (declaresMcp(model.before) || declaresMcp(model.after)) return true
  const entities = [...model.before.entities, ...model.after.entities]
  return entities.length > 0 && entities.every(entity => isMcpKind(entity.kind))
}

/** The kind of declaration an MCP server lists that `kind` names, or none. */
export const mcpKindNamed = (kind: string): McpKind | undefined => (isMcpKind(kind) ? kind : undefined)

/** The kind of section a declaration is in, or none for a declaration an MCP server doesn't list. */
export const mcpKindOf = (entity: Entity | undefined): McpKind | undefined => (entity ? mcpKindNamed(entity.kind) : undefined)

const text = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)

/** A declaration's estimated tokens, when its extraction records them. */
export function tokensOf(entity: Entity | undefined): number | undefined {
  const tokens = entity?.data?.tokens
  return isRecord(tokens) && typeof tokens.estimate === 'number' ? tokens.estimate : undefined
}

/** The estimator a declaration's tokens were estimated with: `1 (typical)`, or none. */
export function estimatorOf(entity: Entity | undefined): string | undefined {
  const tokens = entity?.data?.tokens
  if (!isRecord(tokens)) return undefined
  const estimator = text(tokens.estimator)
  if (!estimator) return undefined
  const family = text(tokens.family)
  return family ? `${estimator} (${family})` : estimator
}

/** The sum of the estimated tokens of `entities`. */
export const totalTokens = (entities: readonly Entity[]): number => entities.reduce((sum, entity) => sum + (tokensOf(entity) ?? 0), 0)

export const descriptionOf = (entity: Entity | undefined): string | undefined => text(entity?.data?.description)

/** A resource's or template's MIME type. */
export const mimeTypeOf = (entity: Entity | undefined): string | undefined => text(entity?.data?.mimeType)

/** A declaration's `data` field that is text, such as a resource's URI. */
export const textField = (entity: Entity | undefined, field: string): string | undefined => text(entity?.data?.[field])

/** One parameter of a declaration: a tool's input, a prompt's argument or a template's variable. */
export interface McpParameter {
  name: string
  type: string
  optional: boolean
}

/** A declaration's parameters, from its contract's first signature. */
export function parametersOf(entity: Entity | undefined): McpParameter[] {
  const contract = entity?.data?.contract
  const signature = isRecord(contract) && Array.isArray(contract.signatures) ? contract.signatures[0] : undefined
  if (!isRecord(signature) || !Array.isArray(signature.parameters)) return []
  return signature.parameters.flatMap(parameter => {
    if (!isRecord(parameter) || typeof parameter.name !== 'string') return []
    const type = isRecord(parameter.type) ? (text(parameter.type.text) ?? 'any') : 'any'
    return [{name: parameter.name, type, optional: parameter.optional === true}]
  })
}

/** A parameter as the view writes it: `limit?: integer`. */
export const parameterText = (parameter: McpParameter): string => `${parameter.name}${parameter.optional ? '?' : ''}: ${parameter.type}`

/** One item of a list that may have changed: its text now (or, removed, its last), its text before, and its change. */
export interface ChangedItem {
  key: string
  label: string
  was?: string | undefined
  change?: ChangeClassification | undefined
}

/**
 * A declaration's parameters across a change, by name: each kept one as it is now (with what it was, when it changed),
 * each added one, and each removed one after them.
 */
export function parameterChanges(before: Entity | undefined, after: Entity | undefined): ChangedItem[] {
  const olds = parametersOf(before)
  const news = parametersOf(after)
  const kept = news.map((parameter): ChangedItem => {
    const old = olds.find(candidate => candidate.name === parameter.name)
    const label = parameterText(parameter)
    if (!old) return {key: parameter.name, label, change: 'added'}
    const was = parameterText(old)
    return was === label ? {key: parameter.name, label} : {key: parameter.name, label, was, change: 'modified'}
  })
  const removed = olds
    .filter(old => !news.some(parameter => parameter.name === old.name))
    .map((old): ChangedItem => ({key: old.name, label: parameterText(old), change: 'removed'}))
  return [...kept, ...removed]
}

/** A field a declaration's definition has besides its name, parameters, description and tokens, which the view says. */
interface Field {
  name: string
  read: (entity: Entity) => string | undefined
}

const attributesOf = (entity: Entity): string[] => {
  const contract = entity.data?.contract
  return isRecord(contract) && Array.isArray(contract.attributes)
    ? contract.attributes.filter((item): item is string => typeof item === 'string')
    : []
}

const returnsOf = (entity: Entity): string | undefined => {
  const contract = entity.data?.contract
  const signature = isRecord(contract) && Array.isArray(contract.signatures) ? contract.signatures[0] : undefined
  return isRecord(signature) && isRecord(signature.returns) ? text(signature.returns.text) : undefined
}

/** What a tool returns, when it declares structured output: content blocks are what every tool returns. */
const outputOf = (entity: Entity): string | undefined => {
  const returns = returnsOf(entity)
  return entity.kind === 'tool' && returns !== 'content' ? returns : undefined
}

const code = (value: string | undefined): string | undefined => (value === undefined ? undefined : `\`${value}\``)

/** The fields a definition change states beside its parameters and description, each a line of prose. */
const fields: Field[] = [
  {name: 'Title', read: entity => code(text(entity.data?.title))},
  {name: 'Name', read: entity => (entity.kind === 'resource' || entity.kind === 'resource-template' ? code(entity.label) : undefined)},
  {name: 'Output', read: entity => code(outputOf(entity))},
  {
    name: 'Annotations',
    read: entity => {
      const attributes = attributesOf(entity)
      return attributes.length ? attributes.map(attribute => `\`${attribute}\``).join(', ') : undefined
    },
  },
]

/** The words for a field that a revision doesn't have. */
const none = 'none'

/**
 * Each field a change moved, as a line of prose (`Title: \`Note index\``) with what it said before: the fields the
 * view has no column for, so a modified declaration states every change it made.
 */
export function fieldChanges(before: Entity, after: Entity): ChangedItem[] {
  return fields.flatMap(field => {
    const was = field.read(before)
    const now = field.read(after)
    if (was === now) return []
    return [{key: field.name, label: `${field.name}: ${now ?? none}`, was: `${field.name}: ${was ?? none}`, change: 'modified' as const}]
  })
}
