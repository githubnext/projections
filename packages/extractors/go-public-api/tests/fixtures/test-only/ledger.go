package ledger

// Ledger records entries.
type Ledger struct{ entries []string }

// New returns an empty ledger.
func New() *Ledger { return &Ledger{} }
