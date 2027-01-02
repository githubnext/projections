package extractor

import (
	"errors"
	"slices"
	"strings"
)

// requireInScope fails when the anchor name, as anchor gave it, is outside a declared scope: an error, not absence, as the other SDKs
// make it, since the revision's files there aren't listed. It is in the scope when Repository.Scope or
// Repository.DeclaredScope holds it, the latter matched as the runner matches its globs, so an anchor a glob declares
// is absent at a revision that lacks it. A pattern (glob) with a wildcard is matched within the listed scope instead:
// the scope can't tell a pattern whose files the revision lacks from one outside it.
func (r *Request) requireInScope(anchor, name string, glob bool) error {
	scope := r.Repository.Scope
	if name == "" || scope == nil || glob && strings.ContainsAny(name, "*?") {
		return nil
	}
	repositoryPath, err := r.anchorPath(anchor, name)
	if err != nil {
		return err
	}
	if slices.ContainsFunc(scope, func(entry string) bool {
		return repositoryPath == entry || strings.HasPrefix(repositoryPath, entry+"/")
	}) {
		return nil
	}
	declared := r.Repository.DeclaredScope
	if declared != nil && withinDeclared(declared, repositoryPath) {
		return nil
	}
	if declared != nil {
		scope = declared
	}
	return errors.New(say(messageAnchorOutsideScope, "anchor", quoted(repositoryPath), "scope", strings.Join(scope, ", ")))
}
