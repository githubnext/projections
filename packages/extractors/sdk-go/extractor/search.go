package extractor

// The searches of an error's tree a failure's summary makes, each bounded so a cycle can't keep the report from being
// written.

import "os/exec"

// held is the first error in err's tree (as errors.As walks it, through Unwrap() error and Unwrap() []error) that
// matches, searching at most maxHeldErrors errors, and whether the search finished: past that, one may be held unseen.
// errors.As stops at the first of a type, a typed nil among them, so one after it, in errors.Join say, would go unseen.
func held(err error, matches func(error) bool) (error, bool) {
	pending := []error{err}
	for searched := 0; len(pending) > 0; searched++ {
		if searched == maxHeldErrors {
			return nil, false
		}
		at := pending[0]
		pending = pending[1:]
		if at == nil {
			continue
		}
		if matches(at) {
			return at, true
		}
		switch tree := at.(type) {
		case interface{ Unwrap() error }:
			pending = append(pending, tree.Unwrap())
		case interface{ Unwrap() []error }:
			pending = append(pending, tree.Unwrap()...)
		}
	}
	return nil, true
}

// failureIn is the [Failed] err reports, as errors.As finds one, depth first and through As methods, but past a typed
// nil, which stops errors.As, and within maxHeldErrors errors, so a cycle can't keep the report from being written.
func failureIn(err error) *Failed {
	pending := []error{err}
	for searched := 0; len(pending) > 0 && searched < maxHeldErrors; searched++ {
		at := pending[len(pending)-1]
		pending = pending[:len(pending)-1]
		if at == nil {
			continue
		}
		if failed, ok := at.(*Failed); ok && failed != nil {
			return failed
		}
		var supplied *Failed
		if as, ok := at.(interface{ As(any) bool }); ok && as.As(&supplied) && supplied != nil {
			return supplied
		}
		switch tree := at.(type) {
		case interface{ Unwrap() error }:
			pending = append(pending, tree.Unwrap())
		case interface{ Unwrap() []error }:
			children := tree.Unwrap()
			// Last pushed, first searched: the first child's branch before the next's.
			for index := len(children) - 1; index >= 0; index-- {
				pending = append(pending, children[index])
			}
		}
	}
	return nil
}

// isProgram is whether err is a program's failure: a tool [Request.Run] ran ([ToolError]), or one os/exec reports, that
// exited ([exec.ExitError]) or never started ([exec.Error]).
func isProgram(err error) bool {
	switch program := err.(type) {
	case *ToolError:
		return program != nil
	case *exec.ExitError:
		return program != nil
	case *exec.Error:
		return program != nil
	}
	return false
}
