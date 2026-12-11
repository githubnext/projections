package ledger_test

import (
	"testing"

	"example.com/ledger"
)

// Fixture is exported, but from an external test package, so it isn't API.
func Fixture() *ledger.Ledger { return ledger.New() }

func TestNew(t *testing.T) { _ = Fixture() }
