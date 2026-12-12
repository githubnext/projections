import type {SummaryNoun} from '@githubnext/projections-renderer-sdk/protocol'
import type {SummaryNouns} from '@githubnext/projections-renderer-kit'

/**
 * The words for the entity kinds the built-in extractors draw on the graph canvas: go-request-flows', aspire-app-model's
 * and openrewrite-data-tables' architecture, scip-file-references' files and github-actions-jobs' DAG. The summary bar
 * counts them in these words, and so do the cards that count cards (a fold of cards removed together, a sibling block's
 * tray, a neighbour group), which say any other kind as written (`kindCountText`). A projection's own
 * `presentation.kinds.<kind>.noun` wins over them.
 */
export const builtInKindNouns: Readonly<Record<string, SummaryNoun>> = {
  // go-request-flows: routes, the functions that serve them and the sinks their flows reach.
  route: {singular: 'route', plural: 'routes'},
  handler: {singular: 'handler', plural: 'handlers'},
  middleware: {singular: 'middleware', plural: 'middleware'},
  function: {singular: 'function', plural: 'functions'},
  database: {singular: 'database', plural: 'databases'},
  cache: {singular: 'cache', plural: 'caches'},
  search: {singular: 'search service', plural: 'search services'},
  storage: {singular: 'storage service', plural: 'storage services'},
  queue: {singular: 'queue', plural: 'queues'},
  'web-service': {singular: 'web service', plural: 'web services'},
  service: {singular: 'service', plural: 'services'},
  'cloud-service': {singular: 'cloud service', plural: 'cloud services'},
  mail: {singular: 'mail service', plural: 'mail services'},
  flag: {singular: 'feature flag', plural: 'feature flags'},
  module: {singular: 'module', plural: 'modules'},
  package: {singular: 'package', plural: 'packages'},
  // aspire-app-model: an AppHost's resources, by the kind of `Add*` call that adds them.
  'app-host': {singular: 'AppHost', plural: 'AppHosts'},
  project: {singular: 'project', plural: 'projects'},
  container: {singular: 'container', plural: 'containers'},
  executable: {singular: 'executable', plural: 'executables'},
  parameter: {singular: 'parameter', plural: 'parameters'},
  'connection-string': {singular: 'connection string', plural: 'connection strings'},
  'external-service': {singular: 'external service', plural: 'external services'},
  'database-server': {singular: 'database server', plural: 'database servers'},
  broker: {singular: 'broker', plural: 'brokers'},
  topic: {singular: 'topic', plural: 'topics'},
  subscription: {singular: 'subscription', plural: 'subscriptions'},
  environment: {singular: 'environment', plural: 'environments'},
  resource: {singular: 'resource', plural: 'resources'},
  // openrewrite-data-tables: build modules, their source files, the packages and types they use, and artifacts.
  source: {singular: 'source file', plural: 'source files'},
  'test-source': {singular: 'test source file', plural: 'test source files'},
  type: {singular: 'type', plural: 'types'},
  artifact: {singular: 'artifact', plural: 'artifacts'},
  // scip-file-references.
  file: {singular: 'file', plural: 'files'},
  // github-actions-jobs, drawn as a DAG.
  job: {singular: 'job', plural: 'jobs'},
  trigger: {singular: 'trigger', plural: 'triggers'},
}

/** A built-in extractor's words for an entity kind (`builtInKindNouns`), or none. */
export function builtInKindNoun(kind: string): SummaryNoun | undefined {
  return Object.hasOwn(builtInKindNouns, kind) ? builtInKindNouns[kind] : undefined
}

/**
 * The summary bar's nouns: the built-in extractors' entity kinds (`builtInKindNouns`), and a DAG's `precedes`
 * relationship, a verb, counted as a dependency (`2 dependencies`), as a job that needs another depends on it. Every
 * other kind keeps the host's words, and every kind its order.
 */
export const graphNouns: SummaryNouns = (kind, collection) => {
  if (collection === 'entities') return builtInKindNoun(kind)
  return kind === 'precedes' ? {singular: 'dependency', plural: 'dependencies'} : undefined
}
