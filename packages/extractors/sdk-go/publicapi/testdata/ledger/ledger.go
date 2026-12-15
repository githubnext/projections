// Package ledger keeps balances.
package ledger

// Ledger holds entries.
type Ledger struct {
	Entries []Entry
}

// Entry is one entry.
type Entry struct {
	Amount int
}

// Add adds an entry.
func (l *Ledger) Add(e Entry) { l.Entries = append(l.Entries, e) }

// Snapshot is a copy of a ledger.
type Snapshot struct {
	Ledger
}
