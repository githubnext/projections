//go:build linux && !(mips || mipsle || mips64 || mips64le)

package extractor

import (
	"syscall"
	"testing"
)

func TestSIGSTKFLTIsNamed(t *testing.T) {
	if got := signalName(syscall.SIGSTKFLT); got != "SIGSTKFLT" {
		t.Fatalf("got %q", got)
	}
}
