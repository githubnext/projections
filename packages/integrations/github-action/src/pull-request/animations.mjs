// The compare command's apng input (render.mjs): each changed projection's comparison recorded as the viewer plays it,
// one looping animated PNG a theme, and which of them the publish command commits. No dependencies.
import {readFileSync, rmSync, statSync} from 'node:fs'
import path from 'node:path'
import {drawAnimations, predatesAnimation, sha256} from '../lib.mjs'
import {maxImageBytes, maxImagesBytes} from '../publish-target.mjs'
import {animationName, annotation, keepNotes, maxAnimationSeconds, themes} from './lib.mjs'

/** Bytes in the megabyte the log and notes count in. */
const megabyte = 1024 * 1024
const megabytes = bytes => `${(bytes / megabyte).toFixed(1)} MB`

/** Why a recording stopped: it reached the end of the run's maxAnimationSeconds. */
const overrun = `it was still recording at the end of the comparison's ${maxAnimationSeconds / 60} minutes of recording`

/**
 * Records the comparison `id` light and dark into `directory` with `show` (the CLI's `show --from` on its comparison,
 * given what to draw where and the `timeout` that stops it at `deadline`, a `performance.now()` time, after which its
 * result says `timedOut`) and `maxWidth`,
 * as its images are drawn (lib.mjs's `drawAnimations`): `{animations}`, both themes' (each with the `bytes`
 * publishedAnimations weighs) or none, as one theme alone would show the other theme's readers the wrong one. What
 * the CLI said is added to `notes`, and why it couldn't, which is warned about. `{refused: true}` when the CLI is from
 * before --apng.
 * @param {{maxWidth?: string, notes: string[], failure: (result: any) => string, deadline: number}} options
 */
async function recordAnimations(directory, id, show, {maxWidth, notes, failure, deadline}) {
  const animations = []
  // At least a millisecond: a timeout of 0 is none at all.
  const bounded = drawing => show(drawing, {timeout: Math.max(1, Math.ceil(deadline - performance.now()))})
  for (const {theme, result} of await drawAnimations(directory, id, bounded, {maxWidth})) {
    if (predatesAnimation(result)) return {animations, refused: true}
    if (result.status !== 0) {
      // Whether the timeout stopped it, as the run says: a timer can fire a little before the clock reaches the deadline.
      const message = result.timedOut ? overrun : failure(result)
      console.log(annotation('warning', `Projection ${id}`, `Couldn't animate it (${theme}): ${message}`))
      notes.push(`Couldn't animate it: ${message}`)
      break
    }
    keepNotes(id, result.stderr, notes)
    const bytes = readFileSync(path.join(directory, animationName(id, theme)))
    animations.push({theme, path: animationName(id, theme), sha256: sha256(bytes), bytes: bytes.length})
  }
  if (animations.length === themes.length) return {animations}
  for (const theme of themes) rmSync(path.join(directory, animationName(id, theme)), {force: true})
  return {animations: []}
}

/**
 * Records `projection`'s comparison (recordAnimations), into its `animations`, when it plays: only a comparison does,
 * and one whose stills couldn't be drawn won't record either. None starts once the run has spent `spent` of its
 * maxAnimationSeconds, which a note says, and one still recording when the run reaches it is stopped, so the stills
 * are written in time. `{refused}` when the CLI is from before --apng, and the `seconds` it took.
 * @param {{maxWidth?: string, notes: string[], failure: (result: any) => string, spent: number}} options
 */
export async function animateProjection(directory, projection, show, options) {
  if (projection.status !== 'changed' || !projection.images?.length) return {seconds: 0}
  if (options.spent >= maxAnimationSeconds) {
    options.notes.push(`Not animated: the comparison spent its ${maxAnimationSeconds / 60} minutes of recording on earlier projections.`)
    return {seconds: 0}
  }
  const started = performance.now()
  const deadline = started + (maxAnimationSeconds - options.spent) * 1000
  const {animations, refused} = await recordAnimations(directory, projection.id, show, {...options, deadline})
  if (animations.length) projection.animations = animations
  return {refused, seconds: (performance.now() - started) / 1000}
}

/**
 * The snapshots.json entries of the animated images publish commits, beside every still: each no larger than one
 * image publish takes, and together within what it takes at once, the earliest projections first. The rest stay in
 * the comparison artifact, with a note on their projection. Each projection's `animations` lose the `bytes`
 * recordAnimations measured, which the index doesn't keep; the log says how many, how large and how long (`seconds`).
 */
export function publishedAnimations(directory, projections, seconds) {
  const animated = projections.filter(projection => projection.animations)
  if (!animated.length) return []
  const stills = projections.flatMap(projection => projection.images ?? [])
  let total = stills.reduce((sum, image) => sum + statSync(path.join(directory, image.path)).size, 0)
  let recorded = 0
  const listed = []
  for (const projection of animated) {
    const bytes = projection.animations.reduce((sum, image) => sum + image.bytes, 0)
    recorded += bytes
    if (projection.animations.every(image => image.bytes <= maxImageBytes) && total + bytes <= maxImagesBytes) {
      total += bytes
      listed.push(
        ...projection.animations.map(({theme, path: file, sha256: digest}) => ({
          id: projection.id,
          theme,
          path: file,
          sha256: digest,
          animated: true,
        })),
      )
    } else {
      const note = `Shown still: its animated images, ${megabytes(bytes)} together, are too large to publish; they're in the comparison artifact.`
      projection.notes = [...(projection.notes ?? []), note]
    }
    for (const image of projection.animations) delete image.bytes
  }
  console.log(`Animated ${animated.length} of ${projections.length} projections, ${megabytes(recorded)} in ${Math.round(seconds)} s`)
  return listed
}
