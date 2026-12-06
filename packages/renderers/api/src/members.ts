// Signature tokens cut into the members of the types and lists they write.

/** A member of a type ends after these tokens (and the space after them)… */
const memberEnds = new Set([';', ',', '{', '(', '['])
/** …and before these: a closing bracket, a union's or an intersection's next member. */
const memberStarts = new Set(['}', ')', ']', '|', '&'])

/**
 * Tokens cut into members, at every depth: an object type's properties, a parameter list's parameters, a union's or an
 * intersection's members, each with the space after it.
 */
export function membersOf(tokens: readonly string[]): string[][] {
  const members: string[][] = []
  let member: string[] = [],
    ended = false
  for (const token of tokens) {
    if (member.length && ((ended && !/^\s/u.test(token)) || memberStarts.has(token))) {
      members.push(member)
      member = []
      ended = false
    }
    member.push(token)
    if (memberEnds.has(token)) ended = true
  }
  if (member.length) members.push(member)
  return members
}
