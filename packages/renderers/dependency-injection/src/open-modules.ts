// Which folded modules the person opened (see `foldModules`), for the composition they are drawn in.
import {useCallback, useState} from 'react'
import {foldId} from './modules.js'

const none: ReadonlySet<string> = new Set()

/**
 * The folded modules the person opened, by their cards' IDs, and the actions that open one (its fold card, which
 * folds it again when it is open and drawn folded) or fold it again (its frame's label). A new `model` (another document, or another scope) starts with every module folded again.
 */
export function useOpenModules(model: unknown): {
  open: ReadonlySet<string>
  openFold: (fold: string) => void
  foldAgain: (fold: string) => void
} {
  const [opened, setOpened] = useState<{model: unknown; folds: ReadonlySet<string>}>({model, folds: none})
  const open = opened.model === model ? opened.folds : none
  const change = useCallback(
    (fold: string, keep: boolean) =>
      setOpened(previous => {
        const folds = new Set(previous.model === model ? previous.folds : none)
        if (keep) folds.add(fold)
        else folds.delete(fold)
        return {model, folds}
      }),
    [model],
  )
  const foldAgain = useCallback((fold: string) => change(fold, false), [change])
  // A fold card opens its module, or folds it again when it is open but the cap left all of it out (`keepOpened`).
  const openFold = useCallback((fold: string) => change(fold, !open.has(fold)), [change, open])
  return {open, openFold, foldAgain}
}

/** Each module drawn open that the person opened from its fold, with the fold's card ID, which folds it again. */
export function openedModules(groups: ReadonlyMap<string, unknown>, open: ReadonlySet<string>): Map<string, string> {
  return new Map([...groups.keys()].filter(module => open.has(foldId(module))).map(module => [module, foldId(module)]))
}
