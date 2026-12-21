//go:build linux && !(mips || mipsle || mips64 || mips64le)

package extractor

import "syscall"

// SIGSTKFLT, which Linux defines everywhere but MIPS.
func init() {
	platformSignals[syscall.SIGSTKFLT] = "SIGSTKFLT"
}
