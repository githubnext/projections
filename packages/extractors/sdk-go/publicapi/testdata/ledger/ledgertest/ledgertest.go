// Package ledgertest helps tests of code that uses ledgers.
package ledgertest

import "example.com/ledger"

// New is an empty ledger.
func New() *ledger.Ledger { return &ledger.Ledger{} }
