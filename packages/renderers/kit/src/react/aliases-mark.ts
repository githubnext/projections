// The other selection IDs an HTML item presents besides its own (`data-entity-aliases`).
import {entityAliasesAttribute} from '@githubnext/projections-renderer-sdk/interactions'

/**
 * An item's `data-entity-aliases` (the SDK's `entityAliasesAttribute`) for the other IDs it presents, as a JSON array;
 * nothing when it presents none, so an item without aliases draws as it did.
 */
export function aliasesMark(aliases: readonly string[] | undefined): Record<string, string> {
  return aliases !== undefined && aliases.length > 0 ? {[entityAliasesAttribute]: JSON.stringify(aliases)} : {}
}
