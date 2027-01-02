// Whether the API still shows what a program with `stripInternal` leaves out of its declaration files: what the
// strip-internal stage's guarantee checks.
import type {Api} from './api.ts'
import {strippedInternal, strippedMember} from './internal.ts'
import {showsInternalEnumMembers} from './internal-enums.ts'
import {showsInternalFacts} from './internal-facts.ts'
import {strippedExport} from './internal-exports.ts'

/**
 * Whether a listed export, drawn declaration or member is one the compiler leaves out of its declaration files, marked
 * `@internal` itself or exported only by an `@internal` export statement, or a drawn enum, class or namespace of types
 * shows a member or fact it leaves out.
 */
export function showsInternal(api: Api): boolean {
  const listed = api.exports.some(item => strippedInternal(api, item.checker, item.symbol) || strippedExport(api, item))
  const declared = api
    .declarations()
    .some(
      declaration =>
        strippedInternal(api, declaration.exported.checker, declaration.exported.symbol) ||
        showsInternalEnumMembers(api, declaration) ||
        showsInternalFacts(api, declaration),
    )
  return listed || declared || api.members().some(member => strippedMember(api, member))
}
