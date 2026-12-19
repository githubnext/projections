package extractor

import (
	"errors"
	"slices"
	"strings"
)

// requireInScope fails when the anchor name is outside a declared scope: an error, not absence, as the other SDKs
// make it, since the revision's files there aren't listed. A pattern (glob) with a wildcard is matched within the
// listed scope instead: the runner expands the scope's own globs against each revision, so the scope can't tell a
// pattern whose files the revision lacks from one outside it.
func (r *Request) requireInScope(name string, glob bool) error {
	scope := r.Repository.Scope
	if name == "" || scope == nil || glob && strings.ContainsAny(name, "*?") {
		return nil
	}
	repositoryPath := name
	if r.Project() != "" {
		repositoryPath = r.Project() + "/" + name
	}
	if !slices.ContainsFunc(scope, func(entry string) bool {
		return repositoryPath == entry || strings.HasPrefix(repositoryPath, entry+"/")
	}) {
		return errors.New(say(messageAnchorOutsideScope, "anchor", quoted(repositoryPath), "scope", strings.Join(scope, ", ")))
	}
	return nil
}
