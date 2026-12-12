// Reading a WebAssembly module's binary encoding: LEB128 integers, names, value types and limits.
import {errors} from '../abi.js'
import {
  hexRadix,
  leb128Continues,
  leb128MaxBytes,
  leb128Payload,
  leb128Radix,
  limitsCustomPageSize,
  limitsHasMaximum,
  wasmRef,
  wasmRefNull,
  wasmValueTypes,
} from '../constants.js'

export type ValueType = string
export interface Limits {
  flags: number
  minimum: number
  maximum?: number
}

export class Reader {
  offset = 0
  readonly bytes: Uint8Array
  readonly end: number

  constructor(bytes: Uint8Array, end = bytes.length) {
    this.bytes = bytes
    this.end = end
  }
  byte(): number {
    const byte = this.offset < this.end ? this.bytes[this.offset++] : undefined
    return byte ?? errors.invalidModule('unexpected end of section')
  }
  unsigned(): number {
    let result = 0
    let scale = 1
    for (let index = 0; index < leb128MaxBytes; index++) {
      const byte = this.byte()
      result += (byte & leb128Payload) * scale
      if ((byte & leb128Continues) === 0) return result
      scale *= leb128Radix
    }
    return errors.invalidModule('malformed LEB128 integer')
  }
  signed(): void {
    for (let index = 0; index < leb128MaxBytes; index++) if ((this.byte() & leb128Continues) === 0) return
    errors.invalidModule('malformed LEB128 integer')
  }
  name(): string {
    const length = this.unsigned()
    if (this.offset + length > this.end) errors.invalidModule('name extends past its section')
    const text = new TextDecoder('utf-8', {fatal: true}).decode(this.bytes.subarray(this.offset, this.offset + length))
    this.offset += length
    return text
  }
  valueType(): ValueType {
    const code = this.byte()
    if (code === wasmRefNull || code === wasmRef) {
      this.signed()
      return 'ref'
    }
    return wasmValueTypes[code] ?? errors.invalidModule(`unsupported value type 0x${code.toString(hexRadix)}`)
  }
  limits(): Limits {
    const flags = this.byte()
    const minimum = this.unsigned()
    const maximum = flags & limitsHasMaximum ? this.unsigned() : undefined
    if (flags & limitsCustomPageSize) this.unsigned()
    return maximum === undefined ? {flags, minimum} : {flags, minimum, maximum}
  }
}
