//go:build darwin || freebsd || openbsd || netbsd || dragonfly

package extractor

import "syscall"

// The signals Darwin and the BSDs name beyond the other Unixes', as Python names them there.
func init() {
	platformSignals[syscall.SIGEMT] = "SIGEMT"
	platformSignals[syscall.SIGINFO] = "SIGINFO"
}
