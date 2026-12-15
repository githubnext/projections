// typescript-public-api's public library: the project it loads, the model of its public API that passes read and
// draw, the utilities a team's conventions use, its named passes and its default composition. The built-in is
// `defaults()` run over `analyze()` (packages/extractors/typescript-public-api/src/typescript.ts); an extension
// composes its own passes on top (packages/extractors/typescript-public-api/README.md#extending). The Node helper
// bundles this module too, so it imports nothing a self-contained helper can't hold.
export {Flow, Graph, Passes} from '../../decomposition.ts'
export type {Edge, Node, Pass} from '../../decomposition.ts'
export {child, ExtractorFailure, failureOf} from '@githubnext/projections-typescript-support/api'
export type {
  Diagnostic,
  Entity,
  Entry,
  Evidence,
  ExportDescription,
  Extraction,
  ExtractorContext,
  Json,
  Package,
  Project,
  Relationship,
  Renderer,
  Toolchain,
  Unresolved,
  Warned,
} from '@githubnext/projections-typescript-support/api'
export {analyze, apiOptions} from './analysis.ts'
export type {Analysis, Options} from './analysis.ts'
export {Api, ENTITY, NAMESPACE, RELATIONSHIP, RESERVED} from './api.ts'
export type {ApiFlow, Declaration, Export, Member, Resolved} from './api.ts'
export {GENERATED_MARKERS} from './constants.ts'
export {declaredIn, generatedSource, hasTag, reexported, tagsOf} from './conventions.ts'
export type {Tag} from './conventions.ts'
export {
  declare,
  defaults,
  drawMembers,
  ECOSYSTEM,
  emptyExtraction,
  exportId,
  exportsOf,
  extract,
  PASS_DECLARATIONS,
  PASS_ENTRIES,
  PASS_EXPORTS,
  PASS_MEMBERS,
  run,
  SCHEMA,
} from './passes.ts'
export type {ApiPass} from './passes.ts'
