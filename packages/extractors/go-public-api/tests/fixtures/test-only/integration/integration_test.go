package integration_test

import (
	"testing"

	"example.com/ledger"
)

// Scenario is exported, but from an external test package in a test-only directory.
func Scenario() *ledger.Ledger { return ledger.New() }

func TestScenario(t *testing.T) { _ = Scenario() }
