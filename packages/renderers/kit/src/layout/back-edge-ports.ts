// Where back edges leave their sources: a port per bundle, shared with the source's relationships drawn alike.
import {portInset, portSpacing} from '../routes/ports.js'
import {compareIds} from './model.js'
import type {CycleRouting, Frame} from './cycle-frame.js'

/** Out ports already on each card's out face, by bundle, as offsets across from its middle. */
function outPorts(input: CycleRouting, frame: Frame): Map<string, Map<string, number>> {
  const ports = new Map<string, Map<string, number>>()
  for (const edge of input.placed) {
    const port = input.ports.get(edge.id)
    if (!port || !input.boxes.has(edge.from)) continue
    const list = ports.get(edge.from) ?? new Map<string, number>()
    if (!list.has(edge.bundle ?? '')) list.set(edge.bundle ?? '', frame.across(port.from))
    ports.set(edge.from, list)
  }
  return ports
}

/**
 * Ports for `count` new bundles on a face whose ports are at `taken` (offsets from its middle), at most `limit` from
 * the middle: past the taken ones toward the lanes, then before them, `portSpacing` apart or as near as needs be; a face
 * with no ports yet takes them centred on its middle. Every bundle drawn differently gets a port of its own.
 */
function freePorts(taken: readonly number[], count: number, limit: number): number[] {
  for (const spacing of [portSpacing, 12, 8, 6]) {
    if (!taken.length) {
      const centred = Array.from({length: count}, (_, index) => (index - (count - 1) / 2) * spacing)
      if (centred.every(offset => Math.abs(offset) <= limit + 1e-6)) return centred
      continue
    }
    const free: number[] = []
    for (let offset = Math.max(...taken) + spacing; offset <= limit + 1e-6; offset += spacing) free.push(offset)
    for (let offset = Math.min(...taken) - spacing; offset >= -limit - 1e-6; offset -= spacing) free.push(offset)
    if (free.length >= count) return free.slice(0, count)
  }
  // More bundles than the face holds a few units apart: spread over it, apart from each other at least.
  return Array.from({length: count}, (_, index) => (count > 1 ? -limit + (2 * limit * index) / (count - 1) : 0))
}

/**
 * Where back edges leave each source, by bundle, as offsets from its out face's middle: a bundle its relationships
 * between the layers already leave from keeps their port, and the bundles only back edges draw get ports of their own,
 * allocated together (see `freePorts`), so none shares another's port and trunk.
 */
export function leavePorts(input: CycleRouting, frame: Frame): Map<string, Map<string, number>> {
  const ports = outPorts(input, frame)
  const needed = new Map<string, Set<string>>()
  for (const edge of input.back) {
    if (ports.get(edge.from)?.has(edge.bundle ?? '')) continue
    needed.set(edge.from, (needed.get(edge.from) ?? new Set<string>()).add(edge.bundle ?? ''))
  }
  for (const [id, bundles] of needed) {
    const box = input.boxes.get(id)
    if (!box) continue
    const list = ports.get(id) ?? new Map<string, number>()
    const offsets = freePorts([...list.values()], bundles.size, frame.breadth(box) / 2 - portInset)
    for (const [index, bundle] of [...bundles].toSorted(compareIds).entries()) list.set(bundle, offsets[index] ?? 0)
    ports.set(id, list)
  }
  return ports
}
