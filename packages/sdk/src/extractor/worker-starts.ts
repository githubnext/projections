// What a worker thread that starts a program (with launch.ts's `WORKER_LAUNCH`) tells the thread that made it, in its
// answers' `events`: that it started it, couldn't, saw it end or stopped it. The worker can't reach the process's record
// of the programs started, so the thread that made it records them (launch.ts).
import {type Start, recordStart} from './launch.ts'

/** What became of the program a worker started, as one of its answers' `events` says it. */
interface WorkerEvent {
  launched?: unknown
  notStarted?: unknown
  ended?: unknown
  stopped?: unknown
}

/** The events `message`, an answer of the worker's, carries: none when it carries none. */
function eventsOf(message: unknown): WorkerEvent[] {
  if (typeof message !== 'object' || message === null || !('events' in message) || !Array.isArray(message.events)) return []
  else return message.events.filter((event: unknown): event is WorkerEvent => typeof event === 'object' && event !== null)
}

/** How a program a worker saw end (`[code, signal]`) ended: its exit code or none, and the signal or none. */
function ending(ended: unknown[]): [number | null, string | null] {
  const [code, signal] = ended
  return [typeof code === 'number' ? code : null, typeof signal === 'string' ? signal : null]
}

/**
 * Records what `message`, an answer of a worker's, says became of the `program` it starts for `purpose`, from `start`
 * on: the latest start.
 */
export function followed(message: unknown, program: string, purpose: string, start: Start | undefined): Start | undefined {
  let latest = start
  for (const event of eventsOf(message)) {
    if (event.launched === true) latest = recordStart(program, purpose, undefined)
    else if (typeof event.notStarted === 'string') latest?.notStarted(event.notStarted)
    else if (Array.isArray(event.ended)) latest?.ended(...ending(event.ended as unknown[]))
    else if (event.stopped === true) latest?.stopped()
  }
  return latest
}
