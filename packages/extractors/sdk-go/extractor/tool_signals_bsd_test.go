//go:build darwin || freebsd || openbsd || netbsd || dragonfly

package extractor

import (
	"syscall"
	"testing"
)

func TestTheSignalsOfDarwinAndTheBSDsAreNamed(t *testing.T) {
	for signal, want := range map[syscall.Signal]string{syscall.SIGEMT: "SIGEMT", syscall.SIGINFO: "SIGINFO"} {
		if got := signalName(signal); got != want {
			t.Fatalf("got %q, want %q", got, want)
		}
	}
}
