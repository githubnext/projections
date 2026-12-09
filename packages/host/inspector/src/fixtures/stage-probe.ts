import type {ProbeCall, ProbeLayoutAnswer, ProbeLayoutRequest} from '@githubnext/projections-renderer-testing'
import {ProbeUnanswered} from '@githubnext/projections-renderer-testing'
import {PROBE_ANSWER_MS} from './constants.js'
import type {LayoutStore} from './layout-store.js'

/**
 * The check probe the Inspector injects into renderer documents in fixtures mode: a message channel to the renderer's
 * frame, and its measurements as requests over it.
 */
export class StageProbe {
  private port: Promise<MessagePort> | undefined
  private readonly requests = new Map<number, {resolve: (value: unknown) => void; reject: (error: Error) => void}>()
  private nextRequest = 1

  /**
   * `target` is the ready renderer's window, or nothing before one is loaded; `layouts` is the store the frame shares
   * layouts with, if it shares them (see `open`).
   */
  constructor(
    private readonly target: () => Window | null | undefined,
    private readonly layouts: () => LayoutStore | undefined = () => undefined,
  ) {}

  /**
   * Connects now, sharing layouts with the store: called as the renderer becomes ready, so the probe offers the store
   * before the renderer is sent the documents it lays out.
   */
  open(): void {
    if (this.port) return
    const port = this.connect(true)
    this.port = port
    port.catch(() => {
      if (this.port === port) this.port = undefined
    })
  }

  /** Forgets the channel; pending measurements fail. */
  reset(): void {
    this.port = undefined
    for (const request of this.requests.values()) request.reject(new Error('The renderer was unloaded'))
    this.requests.clear()
  }

  private connect(layouts = false): Promise<MessagePort> {
    const target = this.target()
    if (!target) return Promise.reject(new Error('Load a renderer before measuring it'))
    const channel = new MessageChannel()
    return new Promise((resolve, reject) => {
      const timer = setTimeout(
        () =>
          reject(
            new Error('The check probe is unavailable: start the Inspector with --fixtures, which injects it into renderer documents'),
          ),
        3000,
      )
      channel.port1.onmessage = ({data}: MessageEvent<{id: number; result?: unknown; error?: string} | ProbeLayoutRequest>) => {
        if ('layouts' in data) {
          this.share(channel.port1, data)
          return
        }
        if (data.id === 0) {
          clearTimeout(timer)
          resolve(channel.port1)
          return
        }
        const request = this.requests.get(data.id)
        if (!request) return
        this.requests.delete(data.id)
        if (data.error !== undefined) request.reject(new Error(data.error))
        else request.resolve(data.result)
      }
      target.postMessage({projectionsProbe: 0, type: 'connect', ...(layouts ? {layouts} : {})}, '*', [channel.port2])
    })
  }

  /** Answers the probe's request about shared layouts from the store, if the stage still shares them. */
  private share(port: MessagePort, request: ProbeLayoutRequest): void {
    const store = this.layouts()
    if (request.layouts === 'set') store?.set(request.key, request.value)
    else port.postMessage({layouts: 'found', id: request.id, value: store?.get(request.key)} satisfies ProbeLayoutAnswer)
  }

  /** Runs a check-probe measurement inside the renderer document. */
  async measure<T = unknown>(call: ProbeCall, args?: unknown): Promise<T> {
    this.port ??= this.connect()
    let port: MessagePort
    try {
      port = await this.port
    } catch (error) {
      this.port = undefined
      throw error
    }
    const id = this.nextRequest++
    return new Promise<T>((resolve, reject) => {
      const timer = setTimeout(() => {
        this.requests.delete(id)
        reject(new ProbeUnanswered(call, PROBE_ANSWER_MS))
      }, PROBE_ANSWER_MS)
      this.requests.set(id, {
        resolve: value => {
          clearTimeout(timer)
          resolve(value as T)
        },
        reject: error => {
          clearTimeout(timer)
          reject(error)
        },
      })
      port.postMessage({id, call, args})
    })
  }
}
