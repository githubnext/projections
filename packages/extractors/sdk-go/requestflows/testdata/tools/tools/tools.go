// Package tools names the tools an agent can call. What a tool may do is decided by which predicate lists it, not by
// what it calls: the convention the extension test teaches the built-in.
package tools

const (
	SearchTool  = "search"
	PublishTool = "publish"
)

// Call is one call of a tool.
type Call struct {
	Name      string
	Arguments string
}

// ReadOnly is whether a tool only reads.
func ReadOnly(name string) bool {
	switch name {
	case SearchTool, "status":
		return true
	}
	return false
}

// Writes is whether a tool's effect is a write that can't be repeated safely.
func Writes(name string) bool {
	return name == PublishTool || name == "archive"
}
