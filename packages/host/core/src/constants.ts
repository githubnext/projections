// Host-wide constants.

/**
 * How far, CSS px, the size a renderer reports its frame was painted at may be from the size the host laid the frame
 * out at and still be that size: the host lays frames out in fractions of a pixel, and a document's viewport is whole.
 */
export const frameSizeTolerance = 1

/** At most this many configuration files are named in an attribution notice (`attributionNotices`); the rest are counted. */
export const attributionNamedFiles = 5
/** A configuration file is named in an attribution notice only when its path is at most this many UTF-8 bytes. */
export const attributionNamedPathBytes = 256
/** Versions are named in an attribution notice only when each is at most this many UTF-8 bytes. */
export const attributionNamedVersionBytes = 64
