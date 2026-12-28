// A value a comparison writes more precisely than either revision alone does, so that its change never reads as none
// (`2.9K → 2.9K`, written `2.893K → 2.89K`), drawn so that at the comparison's endpoints it reads as each revision alone
// writes it.

/** A value as its revision alone writes it, and as the comparison writes it to tell its two revisions apart. */
export interface ToldValue {
  alone: string
  told: string
}

/** A text a changing value crossfades through, and how opaque it is. */
export interface ToldFade {
  text: string
  opacity: number
}

/**
 * The texts a changed value crossfades through over its card's step (`local`, 0 to 1), each with its opacity: Before's
 * as it alone writes it, then Before's and After's as the comparison tells them apart, then After's alone, each stage
 * an equal share of the step. Where the comparison writes a value as its revision alone does, the stage is skipped, so
 * an ordinary change crossfades straight from Before's text to After's. Only the revision's own text shows at 0 and 1,
 * so the endpoints look as each revision does in an unchanged comparison. Every text is returned at every progress, most
 * at no opacity, so a slot can measure its widest.
 */
export function toldApartFades(was: ToldValue, now: ToldValue, local: number): ToldFade[] {
  const texts = [was.alone, was.told, now.told, now.alone].filter((text, index, all) => index === 0 || text !== all[index - 1])
  const stages = texts.length - 1
  const at = Math.min(Math.max(local, 0), 1) * stages
  const stage = Math.min(Math.floor(at), Math.max(0, stages - 1))
  const share = at - stage
  return texts.map((text, index) => {
    if (index === stage) return {text, opacity: 1 - share}
    else if (index === stage + 1) return {text, opacity: share}
    else return {text, opacity: 0}
  })
}
