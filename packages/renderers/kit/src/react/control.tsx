// A content control: a button that does something in the view (expand, sort, show all), and in a still image gives way
// to what it says, or to nothing.
import type {ComponentPropsWithRef, ReactNode} from 'react'
import {Interactive} from './shell/frame.js'

/** Props of `Control`: a `<button>`'s, less its `type`, and what it draws in a still image (`still`). */
export type ControlProps = Omit<ComponentPropsWithRef<'button'>, 'type'> & {
  /**
   * What the control draws in a still image (`useMedium()` is `'static'`), where nothing can be pressed: what it says,
   * when that still matters, such as a fold's count ("3 unchanged fields"), as text with no glyph and no call to act.
   * Leave it out for a control that says nothing on its own, such as a sort arrow or Show all: the still draws nothing
   * in its place, and what is around it takes its room.
   */
  still?: ReactNode
}

/**
 * A control that acts on the view, such as an expand, fold, sort or Show all button: the kit's content button
 * (`.pk-button`), marked as a control (`data-projections-control`) that is its own action, not a selection
 * (`data-projections-action`). In a still image it draws `still`, or nothing, as it renders (the SDK's `Interactive`),
 * so the layout is the still's own, with no gap where the button was. Use it for any button of your own that isn't an
 * item: an item drawn as its own button, which selects it, spreads `useSelectControl()` instead, and stays in a still.
 * Its children are its label (`pk-label`, set on its capitals). Straight in an `EntityCard`, it and its still form
 * (`pk-control-still`) line up with the card's name. `className` adds to `pk-button`, so a quieter control restyles it from there.
 */
export function Control({still, className, children, ...button}: ControlProps): ReactNode {
  // Nothing (`null`, `undefined`, or a conditional's `false`) leaves no form, and no room for one.
  const drawsStill = still !== null && still !== undefined && typeof still !== 'boolean'
  return (
    <Interactive still={drawsStill ? <span className="pk-control-still">{still}</span> : null}>
      <button
        {...button}
        type="button"
        className={className ? `pk-button ${className}` : 'pk-button'}
        data-projections-control=""
        data-projections-action=""
      >
        <span className="pk-label">{children}</span>
      </button>
    </Interactive>
  )
}
