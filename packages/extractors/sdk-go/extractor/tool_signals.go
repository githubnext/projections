package extractor

// The signal that stopped a tool, as a failure's summary names it.

import (
	"fmt"
	"os"
	"syscall"
)

// signalNames are the signals every platform Go runs on names, by their POSIX names; [platformSignals] has the rest a
// platform names.
var signalNames = map[syscall.Signal]string{
	syscall.SIGHUP: "SIGHUP", syscall.SIGINT: "SIGINT", syscall.SIGQUIT: "SIGQUIT", syscall.SIGILL: "SIGILL",
	syscall.SIGTRAP: "SIGTRAP", syscall.SIGABRT: "SIGABRT", syscall.SIGBUS: "SIGBUS", syscall.SIGFPE: "SIGFPE",
	syscall.SIGKILL: "SIGKILL", syscall.SIGSEGV: "SIGSEGV", syscall.SIGPIPE: "SIGPIPE", syscall.SIGALRM: "SIGALRM",
	syscall.SIGTERM: "SIGTERM",
}

// stoppedBy is what stopped the process that ended as state says, said after "was stopped by": its signal's name when
// the platform knows it (SIGKILL), else "signal" and its number, or "a signal" when state doesn't say which.
func stoppedBy(state *os.ProcessState) string {
	signal, ok := signalOf(state)
	if !ok {
		return "a signal"
	}
	return signalName(signal)
}

// signalOf is the signal that stopped the process that ended as state says, if state says one did.
func signalOf(state *os.ProcessState) (syscall.Signal, bool) {
	if state == nil {
		return 0, false
	}
	status, ok := state.Sys().(syscall.WaitStatus)
	if !ok || !status.Signaled() {
		return 0, false
	}
	return status.Signal(), true
}

// signalName is signal's name when the platform knows it (SIGKILL), else "signal" and its number.
func signalName(signal syscall.Signal) string {
	if name, known := knownSignal(signal); known {
		return name
	}
	return fmt.Sprintf("signal %d", int(signal))
}

// knownSignal is signal's name, when the platform knows it (SIGKILL).
func knownSignal(signal syscall.Signal) (string, bool) {
	if name, known := signalNames[signal]; known {
		return name, true
	}
	name, known := platformSignals[signal]
	return name, known
}
