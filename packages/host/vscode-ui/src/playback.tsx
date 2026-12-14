import {useId, useRef, useState, type KeyboardEvent} from 'react'
import {handlePlaybackShortcut, playButton, progressForKey, type ProjectionController} from '@githubnext/projections-host'
import type {VscodeToolbarButton} from '@vscode-elements/elements/dist/vscode-toolbar-button/vscode-toolbar-button.js'
import {RangeInput} from './controls.js'
import {ActionButton} from './elements.js'
import {Menu} from './overlay/menu.js'
import {uiCodicons} from './codicons.js'
import {percentScale} from './constants.js'

const noop = () => undefined

/**
 * The one play button's name, codicon and icon name (`data-icon`), by `playButton`: "Pause" while playing, else "Play
 * forward" or "Play backward" in `nextDirection`; under reduced motion "Show <after>" or "Show <before>".
 */
/** Where playback is, as the slider reads it out: at the before side, at the after side, or in transition. */
function positionText(position: number, beforeLabel: string, afterLabel: string): string {
  if (position === 0) return beforeLabel
  return position === 1 ? afterLabel : 'transition'
}

export function playButtonState(
  p: Pick<ProjectionController, 'playing' | 'nextDirection' | 'reducedMotion'>,
  beforeLabel: string,
  afterLabel: string,
): {label: string; icon: string; iconName: 'play' | 'play-backward' | 'pause'} {
  const {action, direction, label} = playButton(p, beforeLabel, afterLabel)
  if (action === 'pause') return {label, icon: uiCodicons.pause, iconName: 'pause'}
  return direction === 1
    ? {label, icon: uiCodicons.play, iconName: 'play'}
    : {label, icon: uiCodicons.playBackward, iconName: 'play-backward'}
}

/** VSCode Elements' controls that use Space, which the playback shortcut leaves to them (with `spaceKeeping`). */
const vscodeSpaceKeeping = [
  'vscode-toolbar-button',
  'vscode-button',
  'vscode-single-select',
  'vscode-textfield',
  'vscode-checkbox',
  'vscode-radio',
  'vscode-tab-header',
]

/**
 * Space toggles playback (`handlePlaybackShortcut`) from the element whose `onKeyDown` calls this, for example a
 * toolbar or the stage's chrome: not from text fields or controls that use Space themselves (VSCode Elements
 * included), and not from overlays portaled out of it. Returns whether it handled the key. Does nothing unless
 * comparing in animated mode, or with `always` (playback beside the table and text views in every mode,
 * `playbackInViews: 'always'`).
 */
export function handlePlaybackKey(
  event: KeyboardEvent<HTMLElement>,
  p: Pick<ProjectionController, 'comparing' | 'mode' | 'togglePlayback'>,
  always = false,
): boolean {
  if (!p.comparing || (!always && p.mode !== 'animated')) return false
  return handlePlaybackShortcut(event, p, vscodeSpaceKeeping)
}

/**
 * Play, step and scrub an animated comparison, drawn like VS Code's debug toolbar: the play button in the debug
 * continue color (pause in the pause color), the steps as step back and step over, the "Transition" slider (Home and
 * End show either revision, Space on it plays and pauses; it takes the room the group has) and the percentage.
 * Renders nothing unless comparing in animated mode, or with `always` (beside the table and text views in every mode,
 * `playbackInViews: 'always'`). `ends` shows the revision names at the slider's ends. `overflow`
 * moves the steps and the percentage into a "More playback controls" menu, keeping the play button and slider.
 */
export function Playback({
  projection: p,
  beforeLabel,
  afterLabel,
  ends = true,
  overflow = false,
  always = false,
}: {
  projection: ProjectionController
  beforeLabel: string
  afterLabel: string
  ends?: boolean
  overflow?: boolean
  always?: boolean
}) {
  const id = useId()
  const [open, setOpen] = useState(false)
  const more = useRef<VscodeToolbarButton>(null)
  if (!p.comparing || (!always && p.mode !== 'animated')) return null
  const percent = Math.round(p.position * percentScale)
  const play = playButtonState(p, beforeLabel, afterLabel)
  const steps = p.stepEnds.length > 0
  return (
    <div
      className="phv-playback"
      role="group"
      aria-label="Comparison playback"
      data-overflow={overflow || undefined}
      data-playing={p.playing || undefined}
      data-next-direction={p.nextDirection === 1 ? 'forward' : 'backward'}
    >
      <ActionButton
        icon={play.icon}
        label={play.label}
        className="phv-play"
        onClick={p.togglePlayback}
        data-icon={play.iconName}
        data-focus-id="play"
      />
      {!overflow && steps && (
        <>
          <ActionButton
            icon={uiCodicons.previousStep}
            label="Previous step"
            className="phv-step"
            disabled={p.previousStep === undefined}
            onClick={p.stepBack}
            data-icon="previous-step"
            data-focus-id="previous-step"
          />
          <ActionButton
            icon={uiCodicons.nextStep}
            label="Next step"
            className="phv-step"
            disabled={p.nextStep === undefined}
            onClick={p.stepForward}
            data-icon="next-step"
            data-focus-id="next-step"
          />
        </>
      )}
      {ends && (
        <span className="phv-slider-end" aria-hidden="true" title={beforeLabel}>
          {beforeLabel}
        </span>
      )}
      {/* The thumb follows exact progress every frame; only the text is rounded. */}
      <RangeInput
        id={`${id}-progress`}
        label="Transition"
        min={0}
        max={percentScale}
        step="any"
        value={p.position * percentScale}
        onChange={next => p.seek(next / percentScale)}
        onKeyDown={(event: KeyboardEvent<HTMLInputElement>) => {
          const next = progressForKey(event.key, p)
          if (next === undefined) return
          event.preventDefault()
          p.seek(next)
        }}
        valueText={`${percent} percent, ${positionText(p.position, beforeLabel, afterLabel)}`}
        className="phv-progress"
        title={`${beforeLabel} → ${afterLabel}`}
      />
      {ends && (
        <span className="phv-slider-end" aria-hidden="true" title={afterLabel}>
          {afterLabel}
        </span>
      )}
      {overflow ? (
        <>
          <ActionButton
            ref={more}
            icon={uiCodicons.more}
            label="More playback controls"
            popup="menu"
            expanded={open}
            onClick={() => setOpen(!open)}
            data-focus-id="playback-options"
            data-icon="ellipsis"
          />
          <Menu
            open={open}
            onClose={() => setOpen(false)}
            anchor={more}
            label="Playback"
            items={[
              ...(steps
                ? [
                    {
                      id: 'previous-step',
                      label: 'Previous step',
                      icon: uiCodicons.previousStep,
                      disabled: p.previousStep === undefined,
                      onSelect: p.stepBack,
                    },
                    {
                      id: 'next-step',
                      label: 'Next step',
                      icon: uiCodicons.nextStep,
                      disabled: p.nextStep === undefined,
                      onSelect: p.stepForward,
                    },
                  ]
                : []),
              {id: 'position', label: 'Position', detail: `${percent}%`, group: 'position', disabled: true, onSelect: noop},
            ]}
          />
        </>
      ) : (
        <output htmlFor={`${id}-progress`} aria-label="Transition position" className="phv-output phv-percent">
          {percent}%
        </output>
      )}
    </div>
  )
}
