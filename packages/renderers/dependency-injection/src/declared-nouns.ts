import type {DeclaredNouns} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The dependency-injection renderer's words for every kind the DI extractors emit; the relationships that only tie a
 * registration to its service and implementation, or a module to what it provides and imports, are structure.
 */
export const declaredNouns = {
  service: {singular: 'service', plural: 'services'},
  'entities:registration': {singular: 'registration', plural: 'registrations'},
  implementation: {singular: 'implementation', plural: 'implementations'},
  module: {singular: 'module', plural: 'modules'},
  dependsOn: {singular: 'dependency', plural: 'dependencies'},
  resolves: {singular: 'runtime resolution', plural: 'runtime resolutions'},
  aliases: {singular: 'alias', plural: 'aliases'},
  'relationships:registration': false,
  implements: false,
  provides: false,
  imports: false,
} as const satisfies DeclaredNouns
