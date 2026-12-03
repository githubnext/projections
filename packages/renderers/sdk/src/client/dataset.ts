// Setting or removing a data attribute on an element.

/** Sets `data-<name>` to `value`, or removes it when `value` is undefined. */
export function setData(element: HTMLElement, name: string, value: string | undefined): void {
  if (value === undefined) element.removeAttribute(`data-${name}`)
  else element.setAttribute(`data-${name}`, value)
}
