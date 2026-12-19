package extractor

import (
	"errors"
	"slices"
	"strings"
)

// requireInScope fails when the anchor name is outside a declared scope: an error, not absence, as the other SDKs
// make it, since the revision's files there aren't listed. A path, or a pattern without a wildcard, must be in the
// scope; a pattern (glob) with one, only reach into it, since it can match only below the folders before its first
// wildcard. A path's * and ? are characters of its name.
func (r *Request) requireInScope(name string, glob bool) error {
	scope := r.Repository.Scope
	if name == "" || scope == nil {
		return nil
	}
	project := r.Project()
	repositoryPath := name
	if project != "" {
		repositoryPath = project + "/" + name
	}
	segments := strings.Split(name, "/")
	wildcard := slices.IndexFunc(segments, func(segment string) bool { return glob && strings.ContainsAny(segment, "*?") })
	var reachable bool
	if wildcard < 0 {
		reachable = slices.ContainsFunc(scope, func(entry string) bool {
			return repositoryPath == entry || strings.HasPrefix(repositoryPath, entry+"/")
		})
	} else {
		folders := segments[:wildcard]
		if project != "" {
			folders = append([]string{project}, folders...)
		}
		folder := strings.Join(folders, "/")
		reachable = folder == "" || slices.ContainsFunc(scope, func(entry string) bool {
			return entry == folder || strings.HasPrefix(entry, folder+"/") || strings.HasPrefix(folder, entry+"/")
		})
	}
	if !reachable {
		return errors.New(say(messageAnchorOutsideScope, "anchor", quoted(repositoryPath), "scope", strings.Join(scope, ", ")))
	}
	return nil
}
