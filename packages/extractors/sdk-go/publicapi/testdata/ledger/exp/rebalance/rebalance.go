// Package rebalance moves entries between ledgers; under exp/, its API may still change.
package rebalance

import "example.com/ledger"

// Rebalance moves entries from one ledger to another.
func Rebalance(from, to *ledger.Ledger) {}
