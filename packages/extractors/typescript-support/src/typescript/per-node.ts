// A value worked out from a syntax node once, for as long as the node is: the printers ask for the same node's again.
/** `compute` for each node once: what it gives a node is remembered for as long as the node is. */
export function perNode<K extends object, V>(compute: (key: K) => V): (key: K) => V {
  const known = new WeakMap<K, V>()
  return key => {
    const remembered = known.get(key)
    if (remembered !== undefined) return remembered
    const value = compute(key)
    known.set(key, value)
    return value
  }
}
