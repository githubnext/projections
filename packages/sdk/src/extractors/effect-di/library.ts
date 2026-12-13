// effect-di's public library: the facts it reads from a project, the helpers that draw them, its named passes and its
// default composition. The built-in is `defaults()` run over `analyze()` (packages/extractors/effect-di/src/effect.ts);
// an extension composes its own passes on top (packages/extractors/effect-di/README.md#extending). The Node helper
// bundles this module too, so it imports nothing a self-contained helper can't hold.
export {Flow, Graph, Passes} from '../../decomposition.ts'
export type {Edge, Node, Pass} from '../../decomposition.ts'
export {
  classKey,
  declaredTag,
  effectOperation,
  enclosingName,
  ExtractorFailure,
  failureOf,
  layerBindings,
  layerName,
  layerTypes,
  provision,
  Sites,
  symbolAt,
  unresolvedWarnings,
} from '@githubnext/projections-typescript-support/effect'
export type {
  Diagnostic,
  EffectOperation,
  Entity,
  Extraction,
  ExtractorContext,
  LayerBinding,
  LayerReading,
  LayerTypes,
  Project,
  Provision,
  ProvisionSite,
  Relationship,
  Toolchain,
  Unresolved,
  Warned,
} from '@githubnext/projections-typescript-support/effect'
export {analyze, effectOptions} from './analysis.ts'
export type {Analysis, Options, Root, Tag} from './analysis.ts'
export {declare, ENTITY, fileOf, lifetimeOf, register, RELATIONSHIP, RESERVED, service} from './registry.ts'
export type {EffectFlow, ImplementationData, Lifetime, RegistrationData, ServiceData} from './registry.ts'
export {defaults, extract, PASS_LAYERS, PASS_PROVISIONS, PASS_SERVICES, run, SCHEMA, VOCABULARY} from './passes.ts'
export type {EffectPass} from './passes.ts'
