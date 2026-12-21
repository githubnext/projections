//go:build !unix

package extractor

import "syscall"

// platformSignals are none beyond [signalNames] where there's no Unix.
var platformSignals = map[syscall.Signal]string{}
