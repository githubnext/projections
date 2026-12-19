// A declaration's structured signatures (api/v0 `contract.signatures`), which say what its parameters are.

import type {Entity} from '@githubnext/projections-schemas'
import {isRecord, isSignature, listOf, type Signature} from './contract-shapes.js'

/** A signature's structured signatures, one per overload, from its contract (`data.contract.signatures`). */
export function contractSignatures(entity: Entity | undefined): Signature[] | undefined {
  const contract = entity?.data?.contract
  if (!isRecord(contract)) return undefined
  const signatures = listOf(contract.signatures, isSignature)
  return signatures !== undefined && signatures.length > 0 ? signatures : undefined
}

/** The structured signatures of each revision, when its extractor records them (`contractSignatures`). */
export interface SignatureContracts {
  before?: readonly Signature[] | undefined
  after?: readonly Signature[] | undefined
}
