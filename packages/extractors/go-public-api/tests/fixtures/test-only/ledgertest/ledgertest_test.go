package ledgertest

import "testing"

// Fake is exported, but a directory of only _test.go files can't be imported.
func Fake() {}

func TestFake(t *testing.T) { Fake() }
