// An extension of nestjs-di, as a team writes one for its house convention: the shop's workers name the queue each
// consumes with a decorator of its own (`@Consumes('orders')`, Nest's `SetMetadata`), and the extraction draws each
// queue and the service that consumes it beside the built-in's modules, services and registrations. Run it as a custom
// extractor with `main(withQueues)`.
import {
  defaults,
  getMetadata,
  STAGE_REGISTRATIONS,
  type Analysis,
  type NestStage,
  type Options,
  type Pipeline,
} from '@githubnext/projections-sdk/extractors/nestjs-di'

/** The metadata key the shop's `@Consumes` decorator sets on a worker class. */
export const QUEUE = 'shop:queue'

/** A queue a worker consumes. */
export interface QueueData {
  readonly name: string
}

/** Draws each queue a kept registration's class consumes, with a `consumes` relationship from its service. */
export const queues: NestStage = {
  name: 'queues',
  run(context) {
    for (const registration of context.analysis.kept.registrations) {
      // A value provider (`useValue`) has no class to read.
      const worker = registration.wrapper.metatype
      if (typeof worker !== 'function') continue
      const name = getMetadata(QUEUE, worker)
      if (typeof name !== 'string') continue
      const queue = `queue:${name}`
      context.graph.draw<QueueData>({id: queue, kind: 'queue', label: name, data: {name}})
      context.graph.connect({kind: 'consumes', from: registration.service, to: queue})
    }
  },
}

/** The built-in's composition with the shop's convention after its registrations. */
export const withQueues = (options: Options): Pipeline<Analysis> => defaults(options).after(STAGE_REGISTRATIONS, queues)
