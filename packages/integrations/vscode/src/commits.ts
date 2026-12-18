/** A full commit hash: 40 hexadecimal digits in a SHA-1 repository, 64 in a SHA-256 one. */
const fullCommit = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/iu

/** Whether `ref` is a full commit hash, rather than a ref that names one (`HEAD`, a branch) or an abbreviated one. */
export const isFullCommit = (ref: string) => fullCommit.test(ref)
