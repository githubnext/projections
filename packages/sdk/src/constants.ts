// The extractor SDK's limits, each named and documented once (docs/maintainers/linting.md#rules-of-our-own).

/** The most named parts one basis may have. */
export const MAX_BASIS_PARTS = 16
/** The longest value of one basis part, in UTF-8 bytes. */
export const MAX_BASIS_PART_BYTES = 256
/** The buffer `git ls-files` lists a checkout's files into: 1 GiB, enough for any repository Git lists at once. */
export const FILE_LIST_BUFFER = 1024 * 1024 * 1024
