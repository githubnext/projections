import {
  ALLOC_EXPORT,
  ComparatorRuntimeError,
  COMPARE_EXPORT,
  decodeObject,
  decodeOutput,
  errors,
  fail,
  MEMORY_EXPORT,
  PAGE_BYTES,
} from './abi.js'
import {packedHalfBits, packedLowMask, packedResultBits} from './constants/worker.js'

export interface ExecuteRequest {
  /** The module: the rules interpreter, or a test's module speaking its ABI. */
  module: WebAssembly.Module
  input: Uint8Array
  maxMemoryPages: number
  maxOutputBytes: number
  /** The export to call instead of `projections_compare`, whose output is any JSON object. */
  entry?: string
}

// The ABI's functions, which a module can be checked for by type only: their signatures are the module check's.
const isAlloc = (value: unknown): value is (length: number) => number => typeof value === 'function'
const isCompare = (value: unknown): value is (pointer: number, length: number) => bigint => typeof value === 'function'

export type ExecuteResult = {ok: true; value: unknown} | {ok: false; code: ComparatorRuntimeError['code']; message: string}

/**
 * Instantiates the module with no imports and runs one comparison on the
 * calling thread, returning the raw output bytes. Not bounded in time: hosts
 * call it inside a Worker they terminate at the deadline.
 */
export function executeBytes(request: ExecuteRequest): Uint8Array {
  const limitBytes = request.maxMemoryPages * PAGE_BYTES
  let memory: WebAssembly.Memory | undefined
  // Memory never shrinks, so checking its size afterward catches any growth beyond the cap.
  const checkMemory = () => {
    if (memory && memory.buffer.byteLength > limitBytes) errors.memoryLimit(limitBytes)
  }
  try {
    const instance = new WebAssembly.Instance(request.module, {})
    const exports = instance.exports
    const exportedMemory = exports[MEMORY_EXPORT]
    const alloc = exports[ALLOC_EXPORT]
    const entry = request.entry ?? COMPARE_EXPORT
    const compare = exports[entry]
    // The host's module check found these with the ABI's types; a module that slipped past it fails here, not on a call.
    if (!(exportedMemory instanceof WebAssembly.Memory) || !isAlloc(alloc) || !isCompare(compare)) {
      return fail('invalid-export', `comparator module does not export \`${MEMORY_EXPORT}\`, \`${ALLOC_EXPORT}\` and \`${entry}\``)
    }
    const own = exportedMemory
    memory = own
    checkMemory()
    const write = (bytes: Uint8Array): [number, number] => {
      const length = bytes.length
      const pointer = alloc(length)
      checkMemory()
      const start = pointer >>> 0
      if (start + length > own.buffer.byteLength) {
        errors.invalidReturn(
          `${ALLOC_EXPORT}(${length}) returned ${start}, which does not address ${length} bytes of its ${own.buffer.byteLength}-byte memory`,
        )
      }
      new Uint8Array(own.buffer, start, length).set(bytes)
      return [pointer, length]
    }
    const packed = BigInt.asUintN(packedResultBits, compare(...write(request.input)))
    checkMemory()
    const outputStart = Number(packed >> packedHalfBits)
    const outputLength = Number(packed & packedLowMask)
    if (outputLength > request.maxOutputBytes) errors.outputTooLarge(outputLength, request.maxOutputBytes)
    if (outputStart + outputLength > own.buffer.byteLength) {
      errors.invalidReturn(
        `${COMPARE_EXPORT} returned ${outputLength} bytes at ${outputStart}, outside its ${own.buffer.byteLength}-byte memory`,
      )
    }
    return new Uint8Array(own.buffer, outputStart, outputLength).slice()
  } catch (error) {
    checkMemory()
    if (error instanceof ComparatorRuntimeError) throw error
    throw new ComparatorRuntimeError('trap', `comparator trapped: ${error instanceof Error ? error.message : String(error)}`)
  }
}

/** Runs [`executeBytes`] and decodes the output into a structured-cloneable result. */
export function execute(request: ExecuteRequest): ExecuteResult {
  try {
    const output = executeBytes(request)
    return {ok: true, value: request.entry ? decodeObject(output) : decodeOutput(output)}
  } catch (error) {
    if (error instanceof ComparatorRuntimeError) return {ok: false, code: error.code, message: error.message}
    return {ok: false, code: 'worker', message: error instanceof Error ? error.message : String(error)}
  }
}
