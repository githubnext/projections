//go:build linux

package extractor

import "syscall"

// The signals Linux names beyond the other Unixes', as Python names them there.
func init() {
	platformSignals[syscall.SIGPWR] = "SIGPWR"
}
