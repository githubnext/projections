// The contexts a kit renderer's components reach the shell through: the paint gate, frame fill and sizing, and content aspect.
import {createContext, use, useEffect, useLayoutEffect} from 'react'
import type {RendererEnvironment, RendererMedium} from '@githubnext/projections-renderer-sdk/protocol'
import {contentHeightCap, type CoverRect} from '../../fit.js'

const noop = () => undefined

export const PaintGate = createContext<() => () => void>(() => noop)
export interface FrameFillControl {
  /** Starts filling the frame; the returned function stops. */
  start: () => () => void
  /** The content height to report while filling, once known. */
  prefer: (height: number | undefined) => void
}
export const FrameFill = createContext<FrameFillControl>({start: () => noop, prefer: noop})

/**
 * While the calling component is mounted, the renderer fills its frame's
 * height (`.pk[data-fill]`, a flex column whose child takes the remaining
 * height) and reports `preferredHeight` (CSS px) as its content height: the
 * height a host that sizes its frame to the content should give it. A host
 * that sizes the frame itself ignores the report, and the content still fills
 * the frame. Nothing is reported while `preferredHeight` is undefined.
 */
export function useFrameFill(preferredHeight: number | undefined): void {
  const control = use(FrameFill)
  useLayoutEffect(() => control.start(), [control])
  // Before paint, so the host has the height before the paint it is acknowledged with (see `useFrameFillReport`).
  useLayoutEffect(() => {
    control.prefer(preferredHeight)
  }, [control, preferredHeight])
}

export const FrameSizing = createContext<RendererEnvironment['sizing']>(undefined)

/**
 * How the host sizes the frame (`RendererEnvironment.sizing`): `content` when it gives the frame the height the
 * renderer reports, so content fitted to it need only fit its width; `fill` when it sizes the frame itself; undefined
 * when the host doesn't say.
 */
export function useFrameSizing(): RendererEnvironment['sizing'] {
  return use(FrameSizing)
}

export const Selectable = createContext(true)

/**
 * Whether this frame presents a comparison (`RendererProps.comparing`), false for a single extraction. True outside the
 * kit's shell, as a story or test that draws a component with a change means one.
 */
export const Comparing = createContext(true)

/** Whether this frame presents a comparison (`Comparing`). */
export function useComparing(): boolean {
  return use(Comparing)
}

/**
 * The change a status part (a card's footer band, a group's status cell) is given room for: none in a single
 * extraction, where nothing has a status to show. Room reserved there would be blank at the foot of every card, twice
 * its top inset, so the kit reserves it only in a comparison, whatever change a renderer passes.
 */
export function statusRoomFor<Change>(change: Change | undefined, comparing: boolean): Change | undefined {
  return comparing ? change : undefined
}

/**
 * The held pane of side by side or swipe this frame shows (`RendererProps.pane`), undefined in the diff, an animated
 * transition or a single extraction. The kit's change marks read it, so a pane marks only its side's changes, each
 * value as that side has it, in its change's hue, with no signs and nothing struck through.
 */
export const HeldPane = createContext<'before' | 'after' | undefined>(undefined)

/** The held pane this frame shows (`HeldPane`), or undefined. */
export function useHeldPane(): 'before' | 'after' | undefined {
  return use(HeldPane)
}

/**
 * Whether anything can be selected in the host's view (`RendererEnvironment.selectable`): `false` in a read-only view,
 * an embed or a picture, where nothing should keep room for what a selection would show.
 */
export function useSelectable(): boolean {
  return use(Selectable)
}

export const Medium = createContext<RendererMedium>('interactive')

/**
 * The medium the frame is drawn for (`RendererEnvironment.medium`): `static` in a static image or recording, where
 * nothing can be clicked, zoomed or scrolled; else `interactive`. Read it, never guess it.
 */
export function useMedium(): RendererMedium {
  return use(Medium)
}

export const DiffEmphasis = createContext<number | undefined>(undefined)

/**
 * In a static comparison, the diff or a held pane of side by side or swipe, the host's change emphasis (its
 * highlighting: 1 unless turned off); undefined in an animated transition and a single extraction. A part that marks
 * its own change (a `ValueList` item) takes it, rather than the emphasis of the item around it: an unchanged card's
 * emphasis is 0, yet a changed part inside it is still marked (in a held pane, only on its side).
 */
export function useDiffEmphasis(): number | undefined {
  return use(DiffEmphasis)
}

export const FrameViewport = createContext<{width: number; height: number} | undefined>(undefined)

/**
 * The frame's width and the host window's height, CSS px, as the host last reported them (`viewport`); undefined
 * until it has. A content-sized frame lies in its host's scrolling page, so the window's height bounds how tall a
 * stage that pans and zooms should ask to be (see `useFitScale`).
 */
export function useFrameViewport(): {width: number; height: number} | undefined {
  return use(FrameViewport)
}

export const StageInset = createContext<number | undefined>(undefined)

/**
 * The host's `stage-inset` theme token in CSS px (the space between the frame's edges and the content on the stage,
 * on every side), or undefined when the host sends none and the renderer keeps its own. CSS reads it through the kit's
 * stage padding (`pk-stage`, `--pk-stage-padding`); this is for layout computed in script, such as a fitted canvas's
 * padding.
 */
export function useStageInset(): number | undefined {
  return use(StageInset)
}

export const StageInsetTop = createContext<number | undefined>(undefined)

/**
 * The host's `stage-inset-top` theme token in CSS px (the space between the frame's top edge and the content, where
 * the host overlays the frame's top, for example with a pane's label chip), or undefined when the host sends none and
 * the renderer keeps its own top padding. CSS reads it through the kit's stage padding (`pk-stage`,
 * `--pk-stage-padding-top`, the larger of it and `stage-inset`); this is for layout computed in script, such as a
 * fitted canvas's padding.
 */
export function useStageInsetTop(): number | undefined {
  return use(StageInsetTop)
}

export const StageInsetBottom = createContext<number | undefined>(undefined)

/**
 * The host's `stage-inset-bottom` theme token in CSS px (the space between the content and the frame's bottom edge,
 * where the host overlays the frame's foot, for example with a floating legend and summary), or undefined when it
 * sends none. CSS reads it through the kit's stage padding (`--pk-stage-padding-bottom`).
 */
export function useStageInsetBottom(): number | undefined {
  return use(StageInsetBottom)
}

export const StageCover = createContext<readonly CoverRect[] | undefined>(undefined)

/**
 * The rectangles of the frame the host overlays (its `stage-cover` theme token, see `parseStageCover`), CSS px from
 * the frame's top left, or undefined when it sends none. A fitted canvas keeps clear of them only where its drawing
 * would reach them (`useCoveredPadding`); content that scrolls pads by `stage-inset-top` instead.
 */
export function useStageCover(): readonly CoverRect[] | undefined {
  return use(StageCover)
}

export const StageMaxHeight = createContext<string | undefined>(undefined)

/**
 * The most, CSS px, a content-sized stage that pans and zooms asks its host for (see `contentHeightCap`), from the
 * host's optional `stage-max-height` theme token and its viewport; undefined when the host sends no such token. A host
 * that sends it lays the frame in its scrolling page: such a stage also pans by dragging, leaving the wheel to the page.
 */
export function useStageHeightCap(): number | undefined {
  return contentHeightCap(use(StageMaxHeight), use(FrameViewport))
}

/** The `stage-inset` token's value (or `name`'s, another length token) in CSS px, if it is one. */
export function stageInsetOf(
  tokens: Record<string, string> | undefined,
  name: 'stage-inset' | 'stage-inset-top' | 'stage-inset-bottom' = 'stage-inset',
): number | undefined {
  const match = /^\s*(\d+(?:\.\d+)?)(?:px)?\s*$/u.exec(tokens?.[name] ?? '')
  return match ? Number(match[1]) : undefined
}

export const ContentAspect = createContext<(ratio: number | undefined) => void>(noop)

/**
 * Reports the shape (width / height) of the content a renderer fits to its stage, over the whole transition, so a
 * host can arrange held panes (side by side or stacked) for the larger fitted scale. `useFitScale` reports it; call
 * this from a renderer that fits content another way. Nothing is reported while `ratio` is undefined.
 */
export function useContentAspect(ratio: number | undefined): void {
  const report = use(ContentAspect)
  useEffect(() => {
    if (ratio !== undefined && Number.isFinite(ratio) && ratio > 0) report(ratio)
  }, [report, ratio])
}

export const ContentWidth = createContext<(px: number | undefined) => void>(noop)

/**
 * Reports the frame width, CSS px, that draws the content a renderer fits to its stage whole at its own size, with the
 * room around it, over the whole transition, so a host that sizes its box to the content (an image that hugs it) can
 * give the frame that width. `useFitScale` reports it; call this from a renderer that fits content another way, and
 * not from one whose content fills whatever width it is given. Nothing is reported while `px` is undefined.
 */
export function useContentWidth(px: number | undefined): void {
  const report = use(ContentWidth)
  useEffect(() => {
    if (px !== undefined && Number.isFinite(px) && px > 0) report(px)
  }, [report, px])
}

/**
 * Holds the shell's `rendered` acknowledgement while `ready` is false, for a
 * component that paints asynchronously (for example after a layout). The host
 * keeps the frame hidden until the first acknowledgement, so the person never
 * sees a half-drawn first frame, and waits for each one before the next seek.
 */
export function usePaintGate(ready: boolean): void {
  const hold = use(PaintGate)
  useEffect(() => (ready ? undefined : hold()), [ready, hold])
}

/**
 * The shell's hold on its `rendered` acknowledgement (see `usePaintGate`), for
 * a hold taken outside React's render, such as in a `ResizeObserver` whose
 * measurement re-renders only later: call it to hold, and the function it
 * returns to release. Outside a kit renderer it holds nothing.
 */
export function usePaintHold(): () => () => void {
  return use(PaintGate)
}
