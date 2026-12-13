package requestflows

// Method scope: what a handler runs for one HTTP request method. Handlers that serve several methods branch on
// r.Method, so an entry point for one method should take only its own branches.

import (
	"go/token"
	"go/types"
	"slices"
)

// httpPackage and requestMethodField are net/http's path and its Request's method field.
const (
	httpPackage        = "net/http"
	requestMethodField = "Method"
)

// MethodScope says which calls run for one request method: a call doesn't when it is in a branch for other methods
// (`if r.Method == http.MethodPut { … }`, a `switch r.Method` case, or that switch's default when another case
// lists the method), or after a branch that returns for this method (`if r.Method == http.MethodGet { …; return }`,
// `if r.Method != http.MethodPost { return }`). Any other condition doesn't narrow it.
type MethodScope struct {
	facts  *Facts
	method string
	// skipped are the calls from a function to another that run only for other methods, by caller and callee.
	skipped map[[2]*types.Func]bool
}

// ForMethod is the scope of method (`GET`), read from the facts.
func (f *Facts) ForMethod(method string) *MethodScope {
	scope := &MethodScope{facts: f, method: method, skipped: map[[2]*types.Func]bool{}}
	runs := map[[2]*types.Func]bool{}
	for _, call := range f.Calls {
		pair := [2]*types.Func{call.Func, call.Callee}
		if scope.Runs(call) {
			runs[pair] = true
		} else {
			scope.skipped[pair] = true
		}
	}
	for pair := range runs {
		delete(scope.skipped, pair)
	}
	return scope
}

// Runs is whether call runs for the method.
func (s *MethodScope) Runs(call Call) bool {
	return !s.forOthers(call.Branch) && !slices.ContainsFunc(call.Unless, s.returnsFor)
}

// Skips is whether caller calls callee only for other methods: every call it makes to callee is one Runs rejects. A
// call the facts don't record (through an interface or a function value) is never skipped.
func (s *MethodScope) Skips(caller, callee *types.Func) bool {
	return s.skipped[[2]*types.Func{caller, callee}]
}

// Classify is classify with the calls the scope skips skipped.
func (s *MethodScope) Classify(classify Classify) Classify {
	return func(caller, callee *types.Func) (Verdict, Boundary) {
		if s.Skips(caller, callee) {
			return Skip, Boundary{}
		}
		if classify == nil {
			return Follow, Boundary{}
		}
		return classify(caller, callee)
	}
}

// forOthers is whether the branch at index, or one it is inside, runs only for other methods.
func (s *MethodScope) forOthers(index int) bool {
	for _, branch := range s.facts.Chain(index) {
		if slices.ContainsFunc(branch.Conditions, func(condition Condition) bool {
			listed, ok := methodsCompared(condition, token.EQL)
			return ok && !slices.Contains(listed, s.method)
		}) {
			return true
		}
		if branch.Default && slices.ContainsFunc(branch.Siblings, s.onlyFor) {
			return true
		}
	}
	return false
}

// onlyFor is whether the branch at index runs for the method whatever else holds: its one condition is a method test
// that lists the method.
func (s *MethodScope) onlyFor(index int) bool {
	if index < 0 || index >= len(s.facts.Branches) || len(s.facts.Branches[index].Conditions) != 1 {
		return false
	}
	listed, ok := methodsCompared(s.facts.Branches[index].Conditions[0], token.EQL)
	return ok && slices.Contains(listed, s.method)
}

// returnsFor is whether the returning branch at index is taken for the method: its one condition lists the method,
// or each of its conditions is a method it isn't.
func (s *MethodScope) returnsFor(index int) bool {
	if index < 0 || index >= len(s.facts.Branches) {
		return false
	}
	conditions := s.facts.Branches[index].Conditions
	if len(conditions) == 1 {
		if _, ok := methodsCompared(conditions[0], token.EQL); ok {
			return s.onlyFor(index)
		}
	}
	return len(conditions) > 0 && !slices.ContainsFunc(conditions, func(condition Condition) bool {
		listed, ok := methodsCompared(condition, token.NEQ)
		return !ok || slices.Contains(listed, s.method)
	})
}

// methodsCompared are the methods a condition compares a request's Method with by op, when that is all it compares.
func methodsCompared(condition Condition, op token.Token) ([]string, bool) {
	var out []string
	for _, c := range condition.Any {
		if c.Op != op || !requestMethod(c.Subject.Field()) {
			return nil, false
		}
		out = append(out, c.Value.Text)
	}
	return out, len(out) > 0
}

// requestMethod is whether field is net/http's Request.Method.
func requestMethod(field *types.Var) bool {
	return field != nil && field.Pkg() != nil && field.Pkg().Path() == httpPackage && field.Name() == requestMethodField
}
