// The contract reader's default entry point: the definition's inputs parsed against `CONTRACT_OPTIONS`, then read and
// built.
import type {Pipeline} from '@githubnext/projections-sdk/extractor'
import type {Analysis} from './items.ts'
import {contractOptions, type Options} from './options.ts'
import {defaults, extractWith, type Extraction} from './pipeline.ts'
import type {ContractRequest} from './read.ts'

/**
 * The default entry point: read the revision's contract and build its extraction. `compose` gets the definition's options
 * and returns the pipeline, the default build unless given. With `inputs.snapshot`, the extraction is that pre-exported
 * schema.
 */
export async function extract(request: ContractRequest, compose: (options: Options) => Pipeline<Analysis> = defaults): Promise<Extraction> {
  return extractWith(request, contractOptions(request), compose)
}
