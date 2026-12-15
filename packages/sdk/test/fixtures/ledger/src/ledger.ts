/** One line of a ledger. */
export interface Entry {
  readonly account: string
  readonly amount: number
}

export class Ledger {
  readonly entries: Entry[] = []

  add(entry: Entry): void {
    this.entries.push(entry)
  }

  /** @internal */
  debugDump(): string {
    return JSON.stringify(this.entries)
  }
}
