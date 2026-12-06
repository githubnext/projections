// Package shadow declares its own any, which isn't the empty interface.
package shadow

type any string

// Convert takes anything; after, the package's own any.
func Convert(value interface{}) {}
