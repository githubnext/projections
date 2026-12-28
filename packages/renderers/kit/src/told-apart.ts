// A value a comparison writes more precisely than either revision alone does, so that its change never reads as none
// (`2.9K → 2.9K`, written `2.893K → 2.89K`), drawn so that at the comparison's endpoints it reads as each revision alone
// writes it.

/** A share, 0 to 1. */
const clamp = (value: number): number => Math.min(Math.max(value, 0), 1)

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
 * The texts a changed value crossfades through, each with its opacity: Before's as the card's step begins (`local` 0)
 * and After's by its end (`local` 1), each written as the comparison tells the two apart as far as the change is shown
 * (`told`, its emphasis, 0 to 1), and otherwise as its revision alone writes it. So a highlighted change never reads as
 * none (`2.893K → 2.89K`), and where nothing is highlighted, such as at a comparison's endpoints, each revision reads as
 * it does in an unchanged comparison (`2.9K`). Texts that are the same are drawn once, at their combined opacity, so an
 * ordinary change, which each revision writes alike either way, crossfades straight from Before's text to After's.
 * Every text is returned at every progress, some at no opacity, so a slot can measure its widest.
 */
export function toldApartFades(was: ToldValue, now: ToldValue, local: number, told: number): ToldFade[] {
  const step = clamp(local)
  const shown = clamp(told)
  const weighted = [
    {text: was.alone, opacity: (1 - step) * (1 - shown)},
    {text: was.told, opacity: (1 - step) * shown},
    {text: now.told, opacity: step * shown},
    {text: now.alone, opacity: step * (1 - shown)},
  ]
  const fades = new Map<string, number>()
  for (const {text, opacity} of weighted) fades.set(text, (fades.get(text) ?? 0) + opacity)
  return [...fades].map(([text, opacity]) => ({text, opacity}))
}

/**
 * How far a change's values are written as told apart: as far as it is shown (its emphasis), and wholly in a held pane,
 * which compares the two revisions side by side.
 */
export const toldShare = (emphasis: number, held: boolean): number => (held ? 1 : clamp(emphasis))
