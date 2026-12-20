// How a link's drawing breaks the kit's route shape, at rest and while a switch between scopes moves it.
import type {RouteShape, StageSubject} from '../../types.js'
import {routeShapeLimits} from '../../measure/route-craft/constants.js'
import {routeShapeOf} from '../../measure/route-shape.js'
import type {CheckDriver} from '../catalog.js'
import {Skip, type Settings} from '../support.js'
import {recordSwitch, scopeSwitches, switchable} from './switches.js'

/** Lines on how links break the kit's shape: on those that declare they are drawn square, and on the rest. */
export interface ShapeLines {
  square: string[]
  other: string[]
}

/**
 * How the routes drawn while each switch between the Changes scope and All moves the picture break the kit's shape: in
 * the frames between where a route was drawn before the switch and where it rests after it, each link the first time
 * its drawing breaks the shape, one line for each way it does; and how the routes resting in the scope the first
 * switch lands in, which `measured` doesn't load, break it. Lines on links that declare they are drawn square
 * (`MotionFrame.squareRoutes`) are `square`, the rest `other`. None where no switch can be recorded (see `switchable`)
 * or one never lands (`scope-switch` reports that).
 */
export async function movingShapeLines(
  driver: CheckDriver,
  subject: StageSubject,
  {modes}: Settings,
): Promise<ShapeLines> {
  let filter
  try {
    filter = await switchable(driver, subject, modes)
  } catch (error) {
    if (error instanceof Skip) return {square: [], other: []}
    throw error
  }
  const found: ShapeLines = {square: [], other: []}
  const read = new Map<string, RouteShape | undefined>()
  const shapeOf = (key: string, d: string) => {
    if (!read.has(d)) read.set(d, routeShapeOf(key, d))
    return read.get(d)
  }
  for (const [index, [where, to]] of scopeSwitches.entries()) {
    const recording = await recordSwitch({...driver, filter}, to, {routes: true})
    if (!recording) break
    const [first, last] = [recording.frames[0]?.routes ?? {}, recording.frames.at(-1)?.routes ?? {}]
    const square = new Set(recording.frames.flatMap(frame => frame.squareRoutes ?? []))
    const add = (key: string, lines: string[]) => (square.has(key) ? found.square : found.other).push(...lines)
    // The first switch lands in the scope `measured` doesn't load: its routes at rest there are read here.
    if (index === 0) {
      for (const [key, d] of Object.entries(last)) {
        const shape = d === first[key] ? undefined : shapeOf(key, d)
        if (shape) add(key, shapeLines(`At rest after switching ${where}`, {...shape, id: key}))
      }
    }
    const broken = new Set<string>()
    for (const frame of recording.frames.slice(1, -1)) {
      for (const [key, d] of Object.entries(frame.routes ?? {})) {
        // A route drawn as it was before the switch or as it rests after it isn't moving: `measured` reads it at rest.
        if (broken.has(key) || d === first[key] || d === last[key]) continue
        const shape = shapeOf(key, d)
        if (!shape) continue
        broken.add(key)
        add(key, shapeLines(`Switching ${where}, ${Math.round(frame.ms)} ms in`, {...shape, id: key}))
      }
    }
  }
  return found
}

/** How a link's shape breaks the kit's, one line each. */
export function shapeLines(where: string, link: RouteShape): string[] {
  const {standardRadius} = routeShapeLimits
  const lines: string[] = []
  const list = (values: readonly number[]) => values.map(value => `${value}px`).join(', ')
  if (link.diagonal !== undefined && link.diagonal.length > 0) {
    lines.push(
      `${where}, ${link.id} runs diagonally (${list(link.diagonal)}): draw every run horizontal or vertical, as the kit's routes are (\`orthogonalSpline\`)`,
    )
  }
  for (const {degrees, radius} of link.curves ?? []) {
    lines.push(
      `${where}, ${link.id} curves ${degrees}° at a radius of ${radius}px, not a quarter turn square to the page: join its runs with quarter turns (\`orthogonalSpline\`)`,
    )
  }
  if (link.radii !== undefined && link.radii.length > 0) {
    lines.push(
      `${where}, ${link.id} turns at a radius of ${list(link.radii)}: turn at ${standardRadius}px (the kit's \`routeRadius\`), smaller only where a turn meets the next, the route's start or its arrowhead's lead-in`,
    )
  }
  for (const {shift, extent, slant} of link.swoops ?? []) {
    lines.push(
      `${where}, ${link.id} shifts ${shift}px sideways over ${extent}px with a ${slant}px slant: a small shift is a brief S, no longer than two ${standardRadius}px turns with a short slant (\`briefSpline\`)`,
    )
  }
  if (link.kinks !== undefined && link.kinks > 0) {
    lines.push(`${where}, ${link.id} has ${link.kinks} corner(s) drawn without a turn: round each with a quarter turn`)
  }
  return lines
}
