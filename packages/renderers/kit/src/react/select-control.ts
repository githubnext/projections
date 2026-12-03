// The attributes of a control that selects an item: pressed while selected, or inert where nothing can be selected.
import {useCallback} from 'react'
import {useSelectable} from './shell/frame.js'

/**
 * Marks a control whose activation selects an item (`useSelectControl`). Elements that are their own action, such as a
 * toggle or a choice of revision, carry `data-projections-action` instead, so the read-only check passes them by.
 */
export const selectControlAttribute = 'data-projections-select'

/** What `useSelectControl` returns for one control: spread after the element's own attributes. */
export type SelectControlProps =
  | {'data-projections-select': ''; 'aria-pressed': boolean}
  | {'data-projections-select': ''; tabIndex: -1; 'aria-disabled': true}

/**
 * The attributes of a control that selects an item, given whether that item is selected: `aria-pressed` with it, where
 * the host's view is selectable. Where it isn't (`RendererEnvironment.selectable: false`, a read-only embed or a
 * picture), the control leaves the tab order and says it is unavailable, and the shell's `onSelect` does nothing, so it
 * neither takes focus nor acts. Spread the result after the element's own `tabIndex`, as in
 * `<button onClick={() => onSelect(id)} {...selectControl(selected)}>`.
 */
export function useSelectControl(): (selected: boolean) => SelectControlProps {
  const selectable = useSelectable()
  return useCallback(
    (selected: boolean): SelectControlProps =>
      selectable
        ? {[selectControlAttribute]: '', 'aria-pressed': selected}
        : {[selectControlAttribute]: '', tabIndex: -1, 'aria-disabled': true},
    [selectable],
  )
}
