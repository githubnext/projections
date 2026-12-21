//go:build linux

package extractor

import (
	"syscall"
	"testing"
)

func TestTheSignalsOfLinuxAreNamed(t *testing.T) {
	if got := signalName(syscall.SIGPWR); got != "SIGPWR" {
		t.Fatalf("got %q", got)
	}
}
